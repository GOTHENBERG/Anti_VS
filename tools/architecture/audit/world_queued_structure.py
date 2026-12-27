"""Exact ordinary P7 witnesses for kind/id/pos reads in the queued damage Structure case."""
from hashlib import sha256
from collect_world import SIM, require

NAME = "world-queued-structure.tsv"
FILE = "src/ecs/systems/combat.rs"
BODY = "ecs::systems::combat::apply_queued_damage"
P7 = "P7.combat.fifo"
P1 = "P1.combat.fifo"
OWNER = "kernel.structures"
MASK = "authority.structure.selected_state"
NORM = {f"N{i:02}" for i in range(64)}
BOTH = NORM | {p.lower() for p in NORM}
EPOCH = "ordered authority pending between phases, do not confuse queue in scratch with discarded local work"
P1_RECORD = (P1, "st", "st", OWNER, "R", "present", FILE)

def expected():
    return {s: {(P7, OWNER)} for s in TERMINALS}

def require_binding(site, pairs, tags):
    require(site in TERMINALS and pairs == {(P7, OWNER)} and tags == BOTH,
            "wrong queued Structure terminal, phase, owner or cfg")

def sources(root):
    out = {}
    for p, pin in SEALS.items():
        f = root/p
        require(f.resolve().is_relative_to((root/"src").resolve()), "queued Structure source escape")
        b = f.read_bytes()
        require(sha256(b).hexdigest() == pin, "queued Structure source drift: " + p)
        out[p] = b.decode("utf8")
    return out

def report(texts):
    out = ["target\tfile\tbody\tline\tcolumn\texpanded\tmode\tplace\tcall\tphase\tdataset\tread_mask\twrite_mask\tcolumn_type\tcanonical_field\tpath\trow_guard\tepoch\tterminal_guard\tvalue_use\tuncredited\tsource_line_sha256"]
    for s, t in TERMINALS.items():
        out.append("\t".join(map(str, (*s,P7,OWNER,MASK,"-",*t,sha256(texts[FILE].splitlines()[s[3]-1].encode()).hexdigest()))))
    return "\n".join(out) + "\n"

def one(rows, field, value):
    found = [r for r in rows if r[field] == value]
    require(len(found) == 1, "ambiguous queued Structure registry: " + value)
    return found[0]

def registry_check(registry, data, phases, resources, owners, rules):
    a = one(registry["authority_resources"],"id","st")
    t = one(data["physical_storage"],"id","storage.StructureTable")
    ds = one(data["datasets"],"id",OWNER)
    require(owners.get("structures") == OWNER and resources.get("st") == a
            and (a["owner"], a["dataset"], t["owner_authority"], t["current_family"], t["physical_columns"]) ==
            ("StructureTable",OWNER,"src/ecs/world.rs:446",OWNER,13)
            and ds["classification"] == "authoritative" and ds["related_physical_storage_ids"] == [t["id"]]
            and {"structure_type: u8","id: usize","pos: Vec2"} <= set(t["column_root_types"]),
            "queued Structure physical owner")
    join = one(registry["dataset_system_join"],"dataset",OWNER)["systems"]
    for p in (P7,P1):
        require(phases[p] == one(registry["systems"],"id",p)
                and phases[p]["resources"].count(OWNER) == join.count(p) == 1,
                "queued Structure reciprocal owner")
    q, p = phases[P7], phases[P1]
    require(q["checkpoint"] == "P7" and q["cfg"] == "ordinary authority shared sim crate, no external/codec branch"
            and q["source_epoch"] == EPOCH and q["order"].startswith("drain enqueue ordinal;")
            and "Forbidden compaction before queue consume." in q["order"]
            and "Structure chosen row" in q["query"] and "optional popup is independent" in q["scope_note"]
            and q["reads"].count(MASK) == 1 and MASK not in q["writes"]
            and all(q["source_refs"].count(f"{FILE}:{n}")==1 for n in (426,675,677,682,713,717,718,719,721,724,725,742,745))
            and MASK not in rules["phase"].get(P7,{}).get("reads",[]),
            "queued Structure registered P7 read, path, epoch")
    fields = one(registry["alias_sets"],"resource",MASK)["canonical_fields"]
    require(all(fields.count(f)==1 for f in ("structure.kind","structure.id","structure.pos")), "queued Structure exact read alias")
    require(p["checkpoint"] == "P1" and p["cfg"] == "living_combat"
            and [m for m in p["reads"] if m.startswith("st@")] == ["st@now","st@after_combat"]
            and all(f"{FILE}:{n}" not in p["source_refs"] for n in (719,721,725)),
            "queued Structure P1 HOLD epoch drift")

def resolve(sites, pending, tags, texts, phases, resources, owners, data, registry, rules, records, linked, used):
    require(tags == NORM, "queued Structure ordinary cfg")
    require(set(texts) == set(SEALS), "queued Structure source scope")
    for f, t in texts.items():
        require(sha256(t.encode()).hexdigest() == SEALS[f], "queued Structure source drift: " + f)
    registry_check(registry, data, phases, resources, owners, rules)
    for s in CONTEXT:
        require(sites.get(s) == BOTH, "queued Structure missing typed route anchor: " + str(s))
    bindings = expected()
    for s,pairs in bindings.items():
        require_binding(s,pairs,sites.get(s))
        require(pending.get(s) == "mask-only", "queued Structure terminal not pending mask-only")
        require(s not in used and not linked.get(s), "queued Structure duplicate provenance")
        require([record for record,members in records.items() for member in members if member==s] == [P1_RECORD],
                "queued Structure prior source mask changed")
    return report(texts), {s: bindings[s] for s in sites if s in bindings}

SEALS = {'src/content/structures.rs': '13b01a79a772b7a3c111ee926ccdd96d4adba170272b2d3e55976837381206c0',
 'src/ecs/components/combat.rs': '48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4',
 'src/ecs/structures.rs': 'fd4d1b4b245fb16b6106e7e36ff2b44bdff521d320d96f7cdf8780523a9aa04c',
 'src/ecs/systems/combat.rs': 'a08aaa17cea92f92a81a5880dfa837eb35afbadcb4e2685c2dd97fc4b1583f88',
 'src/ecs/systems/coop.rs': 'f45bc52ffb44d613b928dcdad292a4c292f3b330e6b9cce577bf5ccb6158bf53',
 'src/ecs/systems/tick.rs': '541f4da74a4376758562f25fc9a0c22f2880949c19b6beee9727f37fad6b2b18',
 'src/ecs/table.rs': 'f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2',
 'src/ecs/world.rs': '2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff'}

CONTEXT = (('anti_vs_sim',
  'src/ecs/systems/combat.rs',
  'ecs::systems::combat::update_combat_with_presentation',
  422,
  40,
  False,
  'borrow-mut',
  '*',
  'ecs::systems::combat::resolve_mob_contacts'),
 ('anti_vs_sim',
  'src/ecs/systems/combat.rs',
  'ecs::systems::combat::update_combat_with_presentation',
  423,
  46,
  False,
  'borrow-mut',
  '*',
  'ecs::systems::combat::resolve_structure_contacts'),
 ('anti_vs_sim',
  'src/ecs/systems/combat.rs',
  'ecs::systems::combat::update_combat_with_presentation',
  424,
  47,
  False,
  'borrow-mut',
  '*',
  'ecs::systems::combat::resolve_kamikaze_explosions'),
 ('anti_vs_sim',
  'src/ecs/systems/combat.rs',
  'ecs::systems::combat::update_combat_with_presentation',
  426,
  39,
  False,
  'borrow-mut',
  '*',
  'ecs::systems::combat::apply_queued_damage'),
 ('anti_vs_sim',
  'src/ecs/systems/combat.rs',
  'ecs::systems::combat::update_combat_with_presentation',
  427,
  47,
  False,
  'borrow-mut',
  '*',
  'ecs::systems::combat::resolve_projectile_contacts'),
 ('anti_vs_sim',
  'src/ecs/systems/combat.rs',
  'ecs::systems::combat::apply_queued_damage',
  677,
  47,
  False,
  'borrow-mut',
  'damage_queue',
  'std::mem::take'),
 ('anti_vs_sim',
  'src/ecs/systems/combat.rs',
  'ecs::systems::combat::apply_queued_damage',
  712,
  45,
  False,
  'borrow-mut',
  'structures',
  ''),
 ('anti_vs_sim',
  'src/ecs/systems/combat.rs',
  'ecs::systems::combat::apply_queued_damage',
  713,
  37,
  False,
  'borrow',
  '~structures.id',
  'core::slice::<impl [T]>::iter'),
 ('anti_vs_sim',
  'src/ecs/systems/combat.rs',
  'ecs::systems::combat::apply_queued_damage::{closure#1}',
  714,
  71,
  False,
  'borrow',
  '~structures',
  'ecs::systems::combat::structure_accepts_boss_damage'),
 ('anti_vs_sim',
  'src/ecs/systems/combat.rs',
  'ecs::systems::combat::apply_queued_damage',
  716,
  30,
  False,
  'borrow-mut',
  '~structures',
  'ecs::structures::StructureTable::row_mut'),
 ('anti_vs_sim',
  'src/ecs/systems/combat.rs',
  'ecs::systems::combat::apply_queued_damage',
  717,
  38,
  False,
  'borrow',
  '~structures[].resistances',
  'ecs::components::combat::Resistances::calculate_damage'),
 ('anti_vs_sim',
  'src/ecs/systems/coop.rs',
  'ecs::systems::coop::update_all_boss_combat_with_presentation',
  374,
  8,
  False,
  'borrow',
  '*',
  'ecs::world::World::any_boss_alive'),
 ('anti_vs_sim',
  'src/ecs/systems/coop.rs',
  'ecs::systems::coop::update_all_boss_combat_with_presentation',
  375,
  84,
  False,
  'borrow-mut',
  '*',
  'ecs::systems::combat::update_combat_with_presentation'),
 ('anti_vs_sim',
  'src/ecs/systems/coop.rs',
  'ecs::systems::coop::update_post_effects_tick_inner',
  428,
  60,
  False,
  'borrow-mut',
  '*',
  'ecs::systems::coop::update_all_boss_combat_with_presentation'),
 ('anti_vs_sim',
  'src/ecs/systems/tick.rs',
  'ecs::systems::tick::advance_tick',
  154,
  56,
  False,
  'borrow-mut',
  '*',
  'ecs::systems::coop::update_post_effects_tick_inner'))

TERMINALS = {('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::apply_queued_damage', 719, 45, False, 'read', '~structures[].structure_type', 'ecs::systems::combat::is_reward_structure'): ('u8',
                                                                                                                                                                                                  'structure.kind',
                                                                                                                                                                                                  'tick:154 '
                                                                                                                                                                                                  '> '
                                                                                                                                                                                                  'coop:428 '
                                                                                                                                                                                                  'after '
                                                                                                                                                                                                  'movement+environment '
                                                                                                                                                                                                  '> '
                                                                                                                                                                                                  'coop:374 '
                                                                                                                                                                                                  'any_boss_alive '
                                                                                                                                                                                                  'true '
                                                                                                                                                                                                  '> '
                                                                                                                                                                                                  ':375 '
                                                                                                                                                                                                  '> '
                                                                                                                                                                                                  'combat:422/423/424 '
                                                                                                                                                                                                  'returned '
                                                                                                                                                                                                  '> '
                                                                                                                                                                                                  ':426 '
                                                                                                                                                                                                  '(before '
                                                                                                                                                                                                  ':427) '
                                                                                                                                                                                                  '> '
                                                                                                                                                                                                  ':677 '
                                                                                                                                                                                                  'take '
                                                                                                                                                                                                  '> '
                                                                                                                                                                                                  ':682 '
                                                                                                                                                                                                  'FIFO '
                                                                                                                                                                                                  'drain, '
                                                                                                                                                                                                  'Structure '
                                                                                                                                                                                                  ':711',
                                                                                                                                                                                                  ':712-716 '
                                                                                                                                                                                                  'first '
                                                                                                                                                                                                  'eligible '
                                                                                                                                                                                                  'dense '
                                                                                                                                                                                                  'slot '
                                                                                                                                                                                                  'in '
                                                                                                                                                                                                  'current '
                                                                                                                                                                                                  'ID '
                                                                                                                                                                                                  'iteration, '
                                                                                                                                                                                                  'matching '
                                                                                                                                                                                                  'packet '
                                                                                                                                                                                                  'ID '
                                                                                                                                                                                                  'AND '
                                                                                                                                                                                                  'alive '
                                                                                                                                                                                                  '(current>0) '
                                                                                                                                                                                                  'AND '
                                                                                                                                                                                                  '(kind!=obelisk '
                                                                                                                                                                                                  'OR '
                                                                                                                                                                                                  'active); '
                                                                                                                                                                                                  'none '
                                                                                                                                                                                                  '=> '
                                                                                                                                                                                                  'no '
                                                                                                                                                                                                  'R. '
                                                                                                                                                                                                  'Same '
                                                                                                                                                                                                  'StructureMut[slot] '
                                                                                                                                                                                                  'via '
                                                                                                                                                                                                  'packed '
                                                                                                                                                                                                  'row_mut. '
                                                                                                                                                                                                  ':717 '
                                                                                                                                                                                                  'resistance '
                                                                                                                                                                                                  'returned; '
                                                                                                                                                                                                  ':718 '
                                                                                                                                                                                                  'HP '
                                                                                                                                                                                                  'call '
                                                                                                                                                                                                  'returned.',
                                                                                                                                                                                                  'Combat '
                                                                                                                                                                                                  'ordered '
                                                                                                                                                                                                  'P7 '
                                                                                                                                                                                                  'pending '
                                                                                                                                                                                                  'authority, '
                                                                                                                                                                                                  'current '
                                                                                                                                                                                                  'selected '
                                                                                                                                                                                                  'row '
                                                                                                                                                                                                  'at '
                                                                                                                                                                                                  'this '
                                                                                                                                                                                                  'packet '
                                                                                                                                                                                                  'ordinal, '
                                                                                                                                                                                                  'after '
                                                                                                                                                                                                  'preceding '
                                                                                                                                                                                                  'packets '
                                                                                                                                                                                                  'and '
                                                                                                                                                                                                  ':718 '
                                                                                                                                                                                                  'before '
                                                                                                                                                                                                  'later '
                                                                                                                                                                                                  'packets, '
                                                                                                                                                                                                  'no '
                                                                                                                                                                                                  'compaction '
                                                                                                                                                                                                  'in '
                                                                                                                                                                                                  'between. '
                                                                                                                                                                                                  'Not '
                                                                                                                                                                                                  'enqueue '
                                                                                                                                                                                                  'snapshot, '
                                                                                                                                                                                                  'scratch '
                                                                                                                                                                                                  'slot '
                                                                                                                                                                                                  'or '
                                                                                                                                                                                                  'post-phase '
                                                                                                                                                                                                  'snapshot.',
                                                                                                                                                                                                  'each '
                                                                                                                                                                                                  'selected '
                                                                                                                                                                                                  'row '
                                                                                                                                                                                                  'returning '
                                                                                                                                                                                                  'from '
                                                                                                                                                                                                  'HP '
                                                                                                                                                                                                  'call; '
                                                                                                                                                                                                  'LHS '
                                                                                                                                                                                                  'before '
                                                                                                                                                                                                  'applied>0; '
                                                                                                                                                                                                  'includes '
                                                                                                                                                                                                  'zero-applied '
                                                                                                                                                                                                  'or '
                                                                                                                                                                                                  'lethal',
                                                                                                                                                                                                  'reward '
                                                                                                                                                                                                  'predicate: '
                                                                                                                                                                                                  'base/tier '
                                                                                                                                                                                                  'altar '
                                                                                                                                                                                                  'or '
                                                                                                                                                                                                  'obelisk',
                                                                                                                                                                                                  'P1.combat.fifo '
                                                                                                                                                                                                  'HOLD: '
                                                                                                                                                                                                  'st@now '
                                                                                                                                                                                                  'and '
                                                                                                                                                                                                  'st@after_combat '
                                                                                                                                                                                                  'both '
                                                                                                                                                                                                  'R, '
                                                                                                                                                                                                  'no '
                                                                                                                                                                                                  'exact '
                                                                                                                                                                                                  'terminal-to-edition '
                                                                                                                                                                                                  'mapping. '
                                                                                                                                                                                                  'No '
                                                                                                                                                                                                  'P1 '
                                                                                                                                                                                                  'claim, '
                                                                                                                                                                                                  'no '
                                                                                                                                                                                                  'P9 '
                                                                                                                                                                                                  'sink '
                                                                                                                                                                                                  'claim.'),
 ('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::apply_queued_damage', 721, 70, False, 'read', '~structures[].id', ''): ('usize',
                                                                                                                                             'structure.id',
                                                                                                                                             'tick:154 '
                                                                                                                                             '> '
                                                                                                                                             'coop:428 '
                                                                                                                                             'after '
                                                                                                                                             'movement+environment '
                                                                                                                                             '> '
                                                                                                                                             'coop:374 '
                                                                                                                                             'any_boss_alive '
                                                                                                                                             'true '
                                                                                                                                             '> '
                                                                                                                                             ':375 '
                                                                                                                                             '> '
                                                                                                                                             'combat:422/423/424 '
                                                                                                                                             'returned '
                                                                                                                                             '> '
                                                                                                                                             ':426 '
                                                                                                                                             '(before '
                                                                                                                                             ':427) '
                                                                                                                                             '> '
                                                                                                                                             ':677 '
                                                                                                                                             'take '
                                                                                                                                             '> '
                                                                                                                                             ':682 '
                                                                                                                                             'FIFO '
                                                                                                                                             'drain, '
                                                                                                                                             'Structure '
                                                                                                                                             ':711',
                                                                                                                                             ':712-716 '
                                                                                                                                             'first '
                                                                                                                                             'eligible '
                                                                                                                                             'dense '
                                                                                                                                             'slot '
                                                                                                                                             'in '
                                                                                                                                             'current '
                                                                                                                                             'ID '
                                                                                                                                             'iteration, '
                                                                                                                                             'matching '
                                                                                                                                             'packet '
                                                                                                                                             'ID '
                                                                                                                                             'AND '
                                                                                                                                             'alive '
                                                                                                                                             '(current>0) '
                                                                                                                                             'AND '
                                                                                                                                             '(kind!=obelisk '
                                                                                                                                             'OR '
                                                                                                                                             'active); '
                                                                                                                                             'none '
                                                                                                                                             '=> '
                                                                                                                                             'no '
                                                                                                                                             'R. '
                                                                                                                                             'Same '
                                                                                                                                             'StructureMut[slot] '
                                                                                                                                             'via '
                                                                                                                                             'packed '
                                                                                                                                             'row_mut. '
                                                                                                                                             ':717 '
                                                                                                                                             'resistance '
                                                                                                                                             'returned; '
                                                                                                                                             ':718 '
                                                                                                                                             'HP '
                                                                                                                                             'call '
                                                                                                                                             'returned.',
                                                                                                                                             'Combat '
                                                                                                                                             'ordered '
                                                                                                                                             'P7 '
                                                                                                                                             'pending '
                                                                                                                                             'authority, '
                                                                                                                                             'current '
                                                                                                                                             'selected '
                                                                                                                                             'row '
                                                                                                                                             'at '
                                                                                                                                             'this '
                                                                                                                                             'packet '
                                                                                                                                             'ordinal, '
                                                                                                                                             'after '
                                                                                                                                             'preceding '
                                                                                                                                             'packets '
                                                                                                                                             'and '
                                                                                                                                             ':718 '
                                                                                                                                             'before '
                                                                                                                                             'later '
                                                                                                                                             'packets, '
                                                                                                                                             'no '
                                                                                                                                             'compaction '
                                                                                                                                             'in '
                                                                                                                                             'between. '
                                                                                                                                             'Not '
                                                                                                                                             'enqueue '
                                                                                                                                             'snapshot, '
                                                                                                                                             'scratch '
                                                                                                                                             'slot '
                                                                                                                                             'or '
                                                                                                                                             'post-phase '
                                                                                                                                             'snapshot.',
                                                                                                                                             'reward '
                                                                                                                                             'AND '
                                                                                                                                             'applied>0 '
                                                                                                                                             'AND '
                                                                                                                                             'packet.owner_boss_id=Some',
                                                                                                                                             'copy '
                                                                                                                                             'selected '
                                                                                                                                             'row '
                                                                                                                                             'ID '
                                                                                                                                             '(not '
                                                                                                                                             'slot '
                                                                                                                                             'or '
                                                                                                                                             'packet '
                                                                                                                                             'field) '
                                                                                                                                             'for '
                                                                                                                                             'deferred '
                                                                                                                                             '(owner_id,id) '
                                                                                                                                             'contribution '
                                                                                                                                             ':741-742',
                                                                                                                                             'P1.combat.fifo '
                                                                                                                                             'HOLD: '
                                                                                                                                             'st@now '
                                                                                                                                             'and '
                                                                                                                                             'st@after_combat '
                                                                                                                                             'both '
                                                                                                                                             'R, '
                                                                                                                                             'no '
                                                                                                                                             'exact '
                                                                                                                                             'terminal-to-edition '
                                                                                                                                             'mapping. '
                                                                                                                                             'No '
                                                                                                                                             'P1 '
                                                                                                                                             'claim, '
                                                                                                                                             'no '
                                                                                                                                             'P9 '
                                                                                                                                             'sink '
                                                                                                                                             'claim.'),
 ('anti_vs_sim', 'src/ecs/systems/combat.rs', 'ecs::systems::combat::apply_queued_damage', 725, 47, False, 'read', '~structures[].pos', ''): ('Vec2',
                                                                                                                                              'structure.pos',
                                                                                                                                              'tick:154 '
                                                                                                                                              '> '
                                                                                                                                              'coop:428 '
                                                                                                                                              'after '
                                                                                                                                              'movement+environment '
                                                                                                                                              '> '
                                                                                                                                              'coop:374 '
                                                                                                                                              'any_boss_alive '
                                                                                                                                              'true '
                                                                                                                                              '> '
                                                                                                                                              ':375 '
                                                                                                                                              '> '
                                                                                                                                              'combat:422/423/424 '
                                                                                                                                              'returned '
                                                                                                                                              '> '
                                                                                                                                              ':426 '
                                                                                                                                              '(before '
                                                                                                                                              ':427) '
                                                                                                                                              '> '
                                                                                                                                              ':677 '
                                                                                                                                              'take '
                                                                                                                                              '> '
                                                                                                                                              ':682 '
                                                                                                                                              'FIFO '
                                                                                                                                              'drain, '
                                                                                                                                              'Structure '
                                                                                                                                              ':711',
                                                                                                                                              ':712-716 '
                                                                                                                                              'first '
                                                                                                                                              'eligible '
                                                                                                                                              'dense '
                                                                                                                                              'slot '
                                                                                                                                              'in '
                                                                                                                                              'current '
                                                                                                                                              'ID '
                                                                                                                                              'iteration, '
                                                                                                                                              'matching '
                                                                                                                                              'packet '
                                                                                                                                              'ID '
                                                                                                                                              'AND '
                                                                                                                                              'alive '
                                                                                                                                              '(current>0) '
                                                                                                                                              'AND '
                                                                                                                                              '(kind!=obelisk '
                                                                                                                                              'OR '
                                                                                                                                              'active); '
                                                                                                                                              'none '
                                                                                                                                              '=> '
                                                                                                                                              'no '
                                                                                                                                              'R. '
                                                                                                                                              'Same '
                                                                                                                                              'StructureMut[slot] '
                                                                                                                                              'via '
                                                                                                                                              'packed '
                                                                                                                                              'row_mut. '
                                                                                                                                              ':717 '
                                                                                                                                              'resistance '
                                                                                                                                              'returned; '
                                                                                                                                              ':718 '
                                                                                                                                              'HP '
                                                                                                                                              'call '
                                                                                                                                              'returned.',
                                                                                                                                              'Combat '
                                                                                                                                              'ordered '
                                                                                                                                              'P7 '
                                                                                                                                              'pending '
                                                                                                                                              'authority, '
                                                                                                                                              'current '
                                                                                                                                              'selected '
                                                                                                                                              'row '
                                                                                                                                              'at '
                                                                                                                                              'this '
                                                                                                                                              'packet '
                                                                                                                                              'ordinal, '
                                                                                                                                              'after '
                                                                                                                                              'preceding '
                                                                                                                                              'packets '
                                                                                                                                              'and '
                                                                                                                                              ':718 '
                                                                                                                                              'before '
                                                                                                                                              'later '
                                                                                                                                              'packets, '
                                                                                                                                              'no '
                                                                                                                                              'compaction '
                                                                                                                                              'in '
                                                                                                                                              'between. '
                                                                                                                                              'Not '
                                                                                                                                              'enqueue '
                                                                                                                                              'snapshot, '
                                                                                                                                              'scratch '
                                                                                                                                              'slot '
                                                                                                                                              'or '
                                                                                                                                              'post-phase '
                                                                                                                                              'snapshot.',
                                                                                                                                              'cached '
                                                                                                                                              'presentation_enabled '
                                                                                                                                              ':680 '
                                                                                                                                              'true; '
                                                                                                                                              'independent '
                                                                                                                                              'of '
                                                                                                                                              'owner/reward/applied '
                                                                                                                                              'or '
                                                                                                                                              'death',
                                                                                                                                              'copy '
                                                                                                                                              'selected '
                                                                                                                                              'position '
                                                                                                                                              'paired '
                                                                                                                                              'with '
                                                                                                                                              'calculated '
                                                                                                                                              'actual_dmg '
                                                                                                                                              '(not '
                                                                                                                                              'applied) '
                                                                                                                                              'for '
                                                                                                                                              'deferred '
                                                                                                                                              ':744-745',
                                                                                                                                              'P1.combat.fifo '
                                                                                                                                              'HOLD: '
                                                                                                                                              'st@now '
                                                                                                                                              'and '
                                                                                                                                              'st@after_combat '
                                                                                                                                              'both '
                                                                                                                                              'R, '
                                                                                                                                              'no '
                                                                                                                                              'exact '
                                                                                                                                              'terminal-to-edition '
                                                                                                                                              'mapping. '
                                                                                                                                              'No '
                                                                                                                                              'P1 '
                                                                                                                                              'claim, '
                                                                                                                                              'no '
                                                                                                                                              'P9 '
                                                                                                                                              'sink '
                                                                                                                                              'claim.')}
