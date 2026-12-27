"""Four audited direct Phylactery endpoints; no P7, helper, or ownership grants."""
from pathlib import Path
from hashlib import sha256

from collect_world import SIM, require

KIND = "phylactery_four"
NAME = "world-phylactery-four.tsv"
PHASE = "P1.combat.phylactery"
COMBAT = "src/ecs/systems/combat.rs"
COOP = "src/ecs/systems/coop.rs"
BODY = "ecs::systems::combat::apply_phylactery_revives"
CALLER = "ecs::systems::combat::update_combat_with_presentation"
EPOCH = "after_combat"
ROSTER = "kernel.boss.roster"
INVENTORY = "kernel.boss.inventory"
BOTH = {f"{c}{i:02}" for c in ("N", "n") for i in range(64)}
# Semantic order. Column order would incorrectly put the store before its RHS.
TERMS = (
    (1547, 17, "read", "~bosses[].boss_inventory.has_used_phylactery_revive", "bi", INVENTORY, "bool",
     "read after dead and passive tests; the value need not already be false"),
    (1550, 42, "read", "~bosses[].boss_health.max", "bh", ROSTER, "f32",
     "eligible row; RHS max is copied before current is assigned"),
    (1550, 13, "write", "~bosses[].boss_health.current", "bh", ROSTER, "f32",
     "eligible row; replace current with already evaluated max of the same row; not RMW"),
    (1551, 14, "write", "~bosses[].boss_invulnerable_timer", "bt", ROSTER, "f32",
     "eligible row; overwrite with 3.0f32 after current assignment; not RMW"),
)
PINS = {'src/ecs/bosses.rs': '53e3596873364e643fc863bc1fc9503a40d0282e4fe4ea016bd7e022c2cbdce2',
 'src/ecs/components/combat.rs': '48ceebf9a7e0bc0eecf4b90d07e656b44ce3863d7da084ce111a71519bd603c4',
 'src/ecs/components/inventory.rs': 'a7b0100968dba8eff1445492635d1ffd677f4c3f91b5d0a3968a1f3f4bdf29a7',
 'src/ecs/systems/combat.rs': 'a08aaa17cea92f92a81a5880dfa837eb35afbadcb4e2685c2dd97fc4b1583f88',
 'src/ecs/systems/coop.rs': 'f45bc52ffb44d613b928dcdad292a4c292f3b330e6b9cce577bf5ccb6158bf53',
 'src/ecs/table.rs': 'f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2',
 'src/ecs/world.rs': '2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff'}
ANCHORS = {'src/ecs/bosses.rs': {16: '            boss_invulnerable_timer: f32,',
                       45: '            boss_health: Health,',
                       47: '            boss_inventory: BossInventory,'},
 'src/ecs/components/combat.rs': {22: '    pub current: f32,',
                                  23: '    pub max: f32,',
                                  32: '        self.current > 0.0'},
 'src/ecs/components/inventory.rs': {293: '    pub has_used_phylactery_revive: bool,'},
 'src/ecs/systems/combat.rs': {437: '    distribute_gem_xp_and_level_ups(presentation, world, &mut scratch);',
                               438: '    apply_phylactery_revives(presentation, world, &mut scratch);',
                               1542: 'fn apply_phylactery_revives(presentation: &mut dyn PresentationSink, '
                                     'world: &mut World, scratch: &mut CombatScratch) {',
                               1543: '    let CombatScratch { phylactery_bursts, .. } = scratch;',
                               1544: '    for player in world.bosses.iter_mut() {',
                               1545: '        if !player.boss_health.is_alive()',
                               1546: '            && '
                                     'player.boss_inventory.has_passive(PassiveType::RevivalPhylactery)',
                               1547: '            && !player.boss_inventory.has_used_phylactery_revive',
                               1548: '        {',
                               1549: '            player.boss_inventory.has_used_phylactery_revive = true;',
                               1550: '            player.boss_health.current = player.boss_health.max;',
                               1551: '            *player.boss_invulnerable_timer = 3.0;',
                               1552: '            phylactery_bursts.push((*player.id, *player.boss_pos));',
                               1553: '        }'},
 'src/ecs/systems/coop.rs': {374: '    if world.any_boss_alive() {',
                             375: '        '
                                  'crate::ecs::systems::combat::update_combat_with_presentation(presentation, '
                                  'world, dt);',
                             428: '    update_all_boss_combat_with_presentation(presentation, world, dt);',
                             433: '    update_revives_with_presentation(presentation, world, dt);'},
 'src/ecs/table.rs': {47: "        pub struct $row_mut<'a> {",
                      49: "            $(pub $copy: &'a mut $copy_ty,)*",
                      50: "            $(pub $borrow: &'a mut $borrow_ty,)*",
                      191: "            pub fn iter_mut(&mut self) -> $iter_mut<'_> {",
                      194: '                    $($copy: self.$copy.iter_mut(),)*',
                      195: '                    $($borrow: self.$borrow.iter_mut(),)*',
                      236: "            type Item = $row_mut<'a>;",
                      239: '                Some($row_mut {',
                      240: '                    $first: self.$first.next()?,',
                      241: '                    $($copy: self.$copy.next()?,)*',
                      242: '                    $($borrow: self.$borrow.next()?,)*'}}
CONTEXT = (
    (SIM, COOP, "ecs::systems::coop::update_post_effects_tick_inner", 428, 60, False, "borrow-mut", "*",
     "ecs::systems::coop::update_all_boss_combat_with_presentation"),
    (SIM, COOP, "ecs::systems::coop::update_all_boss_combat_with_presentation", 375, 84, False, "borrow-mut", "*", CALLER),
    (SIM, COMBAT, CALLER, 438, 44, False, "borrow-mut", "*", BODY),
    (SIM, COMBAT, BODY, 1544, 25, False, "borrow-mut", "bosses", "ecs::bosses::BossTable::iter_mut"),
    (SIM, COMBAT, BODY, 1545, 13, False, "borrow", "~bosses[].boss_health", "ecs::components::combat::Health::is_alive"),
    (SIM, COMBAT, BODY, 1546, 16, False, "borrow", "~bosses[].boss_inventory",
     "ecs::components::inventory::BossInventory::has_passive"),
)
ROUTE = "coop:428:60 -> coop:374 any boss alive / :375:84 -> combat:438:44"
ROLE = "same BossMut from lockstep BossTable iteration; after dead/passive/unused guard for :1550/:1551"
REGISTERED_EPOCH = "same Combat barrier epoch, serial TTL/HP/compaction changes; committed information may differ after each ordered pass"
EXISTING_EFFECT_ONLY = dict(at=COMBAT + ":438", reads=["bid@now", "bp@after_combat"])
TABLE_TYPES = ("boss_invulnerable_timer: f32", "boss_health: Health", "boss_inventory: BossInventory")

def key(term):
    ln, co, op, place, *_ = term
    return SIM, COMBAT, BODY, ln, co, False, op, place, ""

def expected():
    return {key(t): {(PHASE, t[5])} for t in TERMS}

def require_binding(site, pairs, tags):
    require(site in expected() and pairs == expected()[site] and tags == BOTH,
            f"wrong Phylactery4 terminal, phase, owner or cfg: {site}")

def sources(root):
    out = {}
    for p in PINS:
        f = root / p
        require(f.is_file() and f.resolve() == f and f.is_relative_to(root / "src"),
                "Phylactery4 source path escaped")
        out[p] = f.read_bytes()
    return out

def source_check(blobs):
    require({p: sha256(v).hexdigest() for p,v in blobs.items()} == PINS, "Phylactery4 source pin drift")
    lines = {p: v.decode("utf-8").splitlines() for p,v in blobs.items()}
    require(all(rows[n-1] == s for p,anchors in ANCHORS.items() for rows in [lines[p]] for n,s in anchors.items()),
            "Phylactery4 source guard, row, value or evaluation order drift")
    return lines

def one(rows, field, value):
    matches = [r for r in rows if r[field] == value]
    require(len(matches) == 1, "Phylactery4 missing or duplicate owner/phase: " + value)
    return matches[0]

def registry_check(phases, resources, owners, data, registry, rules):
    reg = one(registry["systems"], "id", PHASE)
    require(reg == phases.get(PHASE) and reg["checkpoint"] == "P1" and reg["source_refs"] == [COMBAT + ":438"] and
            reg["cfg"] == "living_combat" and reg["order"] == "end Combat, not ordinary Revives" and
            reg["apply"] == "effect before alive snapshot" and reg["parallelism"] == "serial" and
            registry["editions"].get(EPOCH) == REGISTERED_EPOCH, "Phylactery4 direct phase/order or epoch drift")
    require(owners.get("bosses") == ROSTER and rules["phase"].get(PHASE) == EXISTING_EFFECT_ONLY and
            all(PHASE not in rules["join"].get(d, []) for d in (ROSTER, INVENTORY)),
            "Phylactery4 old effects or physical root ownership drift")
    table = one(data["physical_storage"], "storage_type", "BossTable")
    require((table["owner_authority"],table["current_family"],table["physical_columns"]) ==
            ("src/ecs/world.rs:424",ROSTER,38) and
            all(table["column_root_types"].count(t)==1 for t in TABLE_TYPES), "Phylactery4 exact BossTable drift")
    inv = one(data["datasets"], "id", INVENTORY)
    one(data["datasets"], "id", ROSTER)
    flag = one(inv["typed_member_hints"], "path", "BossInventory.has_used_phylactery_revive")
    require((flag["rust_type"],flag["source_path"],flag["line"]) == ("bool","src/ecs/components/inventory.rs",293),
            "Phylactery4 exact inventory flag definition drift")
    for term in TERMS:
        _, _, op, _, mask, ds, *_ = term
        r = one(registry["authority_resources"], "id", mask)
        require(resources.get(mask) == r and (r["owner"],r["dataset"]) == ("BossTable",ds),
                "Phylactery4 wrong exact authority resource: " + mask)
        require(one(registry["dataset_system_join"],"dataset",ds)["systems"].count(PHASE) ==
                reg["resources"].count(ds) == 1, "Phylactery4 missing reciprocal owner: " + ds)
        require(reg["reads" if op == "read" else "writes"].count(mask + "@" + EPOCH) == 1,
                "Phylactery4 exact read/write epoch drift: " + mask)

def report(lines):
    rows = ["target file body line column expanded mode place call phase dataset mask value_type order guard caller source_line_sha256".replace(" ","\t")]
    for i,t in enumerate(TERMS,1):
        line,_,op,_,mask,ds,ty,guard=t
        s=lines[COMBAT][line-1]
        tail=(PHASE,ds,mask+"@"+EPOCH,ty,i,guard+"; "+ROLE,ROUTE,sha256(s.encode()).hexdigest())
        rows.append("\t".join(map(str,(*key(t),*tail))))
    return "\n".join(rows)+"\n"

def resolve(*, sites,pending,tags,blobs,phases,resources,owners,data,registry,rules,records,linked,used):
    lines=source_check(blobs)
    registry_check(phases,resources,owners,data,registry,rules)
    require(all(sites.get(k) == BOTH for k in CONTEXT), "Phylactery4 missing typed direct route or row guard")
    require(len({s for s in sites if s[:3] == (SIM,COMBAT,BODY)}) == 12,
            "Phylactery4 typed body shape changed")
    result=expected()
    # Central records corroborate permission only. Exact typed sites plus the above
    # source and route proof are what allow this one new phase binding per site.
    for t in TERMS:
        _,_,op,_,mask,ds,*_=t
        s=key(t)
        require_binding(s,result[s],sites.get(s))
        require({tag for tag in BOTH if tag.isupper()} == tags and pending.get(s) == "mask-only" and not linked.get(s) and s not in used,
                "Phylactery4 stale pending or prior phase credit")
        m=(PHASE,mask,mask,ds,"R" if op=="read" else "W","present",COMBAT)
        require(records.get(m,()).count(s)==1,"Phylactery4 missing exact present mask site")
    return report(lines),{site: result[site] for site in sites if site in result}
