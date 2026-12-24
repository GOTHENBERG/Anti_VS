"""Compare physical accesses with named resource masks for non-test systems.

A route is a consumer to inspect, not a proof that every call reaches it. A
missing literal mask can be intentional (e.g. taking a reusable empty buffer).
"""
from collections import defaultdict

from collect_world import SIM, require

# P1 uses the short names of authority_resources before the @edition suffix.
# Keep columns without an unambiguous typed owner visible as '?'.
TABLES = {
    "bosses": {
        "bid": "id",
        "bin": "accepted_remote_dash human_controlled input_aim_dir input_dash_pressed input_move_dir",
        "bp": "boss_facing boss_pos boss_vel boss_still_time",
        "bt": "boss_dash_cooldown boss_invulnerable_timer boss_poison_dps boss_poison_timer",
        "bdt": "boss_damage_taken_timer", "bh": "boss_health", "br": "boss_resistances",
        "bai": ("boss_policy_dash boss_policy_dash_dir boss_policy_has_cached_action boss_policy_move_dir "
                "boss_policy_move_mag boss_policy_rest boss_policy_think_ticks"),
        "bs": "death_ray_active blade_squall_angle light_bastion_angle",
        "bi": "boss_inventory",
        "bo": "pending_level_ups pending_relic_choices level_up_options perk_offer_id",
        "rev": "revive_progress",
    },
    "mobs": {"mi": "id tier is_hero owner_hero_id", "mv": "pos knockback_vel speed radius",
             "mh": "health resistances status last_hit_boss_id"},
    "directors": {"di": "altar_cooldown income_rate income_timer points time_since_last_spawn wall_cooldown",
                  "dspawn": "total_mobs_spawned"},
    "scratch": {"cs": "combat", "drain": "damage_drains", "ss": "skills"},
}
SINGLE = {
    "match_rules": "rules", "simulation_tick": "clock", "game_time": "clock",
    "boss_model": "model", "is_network_paused": "pause", "damage_queue": "fifo",
    "total_damage_dealt_to_boss": "total", "soul_link_tension": "link",
    "acid_pools": "pools", "black_holes": "pools", "crowd_grid": "crowd",
    "structures": "st", "gems": "g", "projectiles": "pr",
}
COMMAND = {"bo": "authority.boss.pending", "bh": "authority.boss.hp", "bp": "authority.boss.motion",
           "bi": "authority.boss.inventory", "br": "authority.boss.status"}

# Physical fields for which P1 has no unique typed short name. In particular
# do not silently map an arbitrary field to the whole-World delegate "x".
UNMAPPED = {
    "mobs.is_undead": "bool", "mobs.damage": "f32", "mobs.knockback_immune": "bool",
    "mobs.hero_enrage_timer": "f32", "mobs.hero_skill_timers": "[f32;4]",
    "mobs.attack_count": "u32", "mobs.has_duplicated": "bool",
    "directors.hero_cooldown": "f32", "bosses.boss_mushroom_still_time": "f32",
    "boss_altars_destroyed_total": "usize", "boss_obelisks_deactivated_total": "usize",
    "obelisk_cycle_timer": "f32", "is_headless": "bool",
}


def resource_for(site):
    parts = site.place.lstrip("~").replace("[]", "").split(".")
    if parts[0] in SINGLE:
        return SINGLE[parts[0]]
    if len(parts) > 1:
        for name, fields in TABLES.get(parts[0], {}).items():
            if parts[1] in fields.split():
                return name
    return "?"


# Functions shared by several tick stages have several routes. Keep the
# command-side lens separate from the P1 tick, even for the same helper.
ROUTES = {
    "match_finished": "entry.gate",
    "step_match": "entry.gate",
    "step_match_observed": "entry.gate",
    "update_director": "dec.upkeep",
    "update_player_boss": "dec.player",
    "update_boss_ai": "dec.ai",
    "compute_heuristic_movement": "dec.ai",
    "update_boss_timers": "dec.player dec.ai",
    "resolve_boss_dash": "dec.player dec.ai",
    "clamp_boss_to_arena": "dec.player dec.ai",
    "apply_perk_choice": "skills.levels P7.command.perk_effects",
    "record_perk_announcement": "skills.levels P7.command.perk_effects",
    "apply_player_perk_choice_by_index": "P7.command.entryperk",
    "apply_pending_level_ups": "skills.levels",
    "update_all_boss_effects": "skills.ray",
    "update_meditation": "skills.meditate",
    "update_skills": "skills.personal",
    "select_cluster_density_target": "skills.personal",
    "select_nearest_target": "skills.personal",
    "update_world_structures": "skills.structures",
    "update_enemy_mob_attacks": "skills.ranged",
    "update_soul_link": "skills.link",
    "update_black_holes": "skills.holes",
    "update_heroes_and_clones": "skills.heroes",
    "update_coop_boss_environment": "move.env",
    "resolve_mob_contacts": "combat.mob",
    "resolve_structure_contacts": "combat.structures",
    "boss_slot_is_invulnerable": "combat.fifo",
    "apply_queued_damage": "combat.fifo",
    "apply_damage_to_boss_slot": "combat.mob combat.kamikaze combat.fifo combat.projectiles",
    "apply_pestilence_poison_to_slot": "combat.mob combat.projectiles",
    "resolve_projectile_contacts": "combat.projectiles",
    "apply_chain_lightning": "combat.chain",
    "apply_mortar_explosions": "combat.mortar",
    "expire_projectiles": "combat.expire",
    "collect_structure_deaths_and_rewards": "combat.structure_deaths",
    "grant_boss_relic_reward": "combat.structure_deaths",
    "distribute_gem_xp_and_level_ups": "combat.xp",
    "apply_phylactery_revives": "combat.phylactery",
    "update_revives": "rev.commit",
    # Public standalone action helper. No ordinary tick caller established.
    "tick_coop_boss_timers": "-",
}
STAGES = {
    "advance_tick": [(116, "dec.clock"), (121, "dec.callback"), (136, "dec.input"), (141, "dec.log")],
    "update_movement": [(185, "move.snapshot"), (213, "move.mob"), (361, "move.projectile"),
                        (405, "move.pools"), (447, "move.primary"), (492, "move.gems")],
    "update_combat": [(418, "combat.init"), (448, "combat.finish")],
}


def routes(site):
    name = site.body.split("::")[3].removesuffix("_with_presentation")
    if name in STAGES:
        return [next(stage for end, stage in STAGES[name] if site.line <= end)]
    return ROUTES[name].split()


def directions(site):
    if site.mode == "borrow-mut" and site.call in ("std::mem::take", "std::option::Option::<T>::take"):
        return "RW"
    return {"read": "R", "write": "W", "rmw": "RW"}.get(site.mode, "")


def mask_status(row, dataset, mask, direction):
    # Compare literal resource membership. Edition and actual reachability
    # require the exact scoped anchors in check_links or a separate review.
    if mask == "?":
        return "column-review"
    missing = []
    if dataset not in row["resources"]:
        missing.append("owner")
    for flag, field in (("R", "reads"), ("W", "writes")):
        if flag in direction and not any(v.split("@")[0] == mask for v in row[field]):
            missing.append(flag)
    return "missing-" + "+".join(missing) if missing else "present"


def compare_masks(sites, phases, resources, owners, *, record_site=None):
    groups = defaultdict(list)
    physical = defaultdict(set)
    selected = set()

    def record(s, phase, mask=None):
        resource = resource_for(s)
        direction = directions(s)
        dataset = resources[resource]["dataset"] if resource != "?" else "?"
        if phase == "-":
            status = "caller-review"
        else:
            if not phase.startswith(("P7.", "P6.")):
                phase = "P1." + phase
            if mask is None and phase.startswith("P7.command."):
                mask = "authority.boss.offer" if "level_up_options" in s.place else COMMAND[resource]
            status = mask_status(phases[phase], dataset, mask or resource, direction)
        key = phase, resource, mask or resource, dataset, direction, status, s.file
        if record_site is not None:
            record_site(key, s)
        groups[key].append(f"{s.line}:{s.column}={s.place}")
        if resource == "?":
            field = s.place.lstrip("~").replace("[]", "")
            require(field in UNMAPPED, f"unreviewed column {s}")
            physical[key].add(f"{field}:{UNMAPPED[field]}={owners[s.root()]}")
        selected.add(s)

    for site, tags in sorted(sites.items()):
        if site.target != SIM or not any(t.isupper() for t in tags) or not directions(site):
            continue
        # cfg can renumber a closure without moving the actual access. Keep
        # the compiler identities in the detailed ledger, count this site once.
        site = site._replace(body=site.body.split("::{closure#")[0])
        if site in selected:
            continue
        if site.file.startswith("src/ecs/systems/"):
            require(site.body.startswith("ecs::systems::"), f"review owner {site}")
            for phase in routes(site):
                record(site, phase)
        # Additional, narrower checks. A P1 match need not imply a P7 match.
        loc = site.file, site.line
        if loc == ("src/ecs/systems/combat.rs", 855):
            record(site, "P7.combat.boss_projectiles", "authority.proj.contact_budget")
        if loc == ("src/ecs/systems/coop.rs", 230):
            record(site, "P7.skills.link", "authority.boss.motion")
        if site.file == "src/ecs/systems/skills.rs":
            if site.line == 2000:
                record(site, "P7.skills.holes", "authority.boss.damage_total")
            if site.place.startswith("scratch.skills."):
                stage = next(k for end, k in [(1649, "weapon_scratch"), (1737, "ranged"),
                                              (1943, "structure_spawn"), (2007, "holes"),
                                              (2348, "hero_clone")] if site.line <= end)
                record(site, "P7.skills." + stage, "authority.skill_scratch")
        if loc == ("src/content/mobs.rs", 529):
            record(site, "skills.structures")
            record(site, "P7.skills.structure_spawn", "authority.director.spawn_count")
        if loc == ("src/content/mobs.rs", 314):
            for phase in ("P7.command.squads", "P7.command.maxsquads"):
                record(site, phase, "authority.director.spawn_count")
            for phase in ("P6.AI1.director_neural_apply", "P6.AI1.director_fallback_apply"):
                record(site, phase, "world.director.spawn_count")

    header = "phase resource mask dataset direction status source positions unbound_fields".split()
    lines = ["\t".join(header)]
    for key, places in sorted(groups.items()):
        lines.append("\t".join([*key, " ".join(places), " ".join(sorted(physical[key])) or "-"]))
    return "\n".join(lines) + "\n", len(selected)
