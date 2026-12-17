use glam::Vec2;
use crate::presentation::*;
#[cfg(feature = "allocation-profile")]
use crate::audit_timing::{Section, scope};
use crate::core::{rand, spatial_grid::SpatialGrid};
use crate::ecs::components::combat::{DamagePacket, DamageTarget, DamageType, Faction, Resistances};
use crate::ecs::components::inventory::{BossInventory, DamageSourceKind, PassiveType, WeaponType};
use crate::ecs::mobs::VisibleMobs;
use crate::ecs::world::{BossRoster, PlayerId, SoulGemEntity, World};

// These slots are valid inside a tick; long-lived ownership uses the player ID.
type BossSlot = usize;
use crate::content::mobs::{BOSS_BODY_RADIUS, contact_reach};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(test, derive(Debug))]
enum ProjectileTarget {
    Mob(usize),
    Structure(usize),
}

#[cfg_attr(test, derive(Clone, Copy, Debug, PartialEq))]
struct ProjectileContact {
    distance: f64,
    id: usize,
    target: ProjectileTarget,
}

struct ChainLightning {
    start_pos: Vec2,
    initial_target_id: usize,
    max_jumps: usize,
    jump_radius: f32,
    damage: f32,
    owner_id: Option<PlayerId>,
}

impl ProjectileContact {
    fn compare(&self, other: &Self) -> std::cmp::Ordering {
        self.distance.total_cmp(&other.distance)
            .then_with(|| self.id.cmp(&other.id))
            .then_with(|| self.target.cmp(&other.target))
    }
}

fn keep_first_projectile_contacts(contacts: &mut Vec<ProjectileContact>, limit: usize) {
    if limit == 0 {
        contacts.clear();
    } else if limit < contacts.len() {
        let (before_last, _, _) = contacts.select_nth_unstable_by(limit - 1, ProjectileContact::compare);
        before_last.sort_unstable_by(ProjectileContact::compare);
        contacts.truncate(limit);
    } else {
        contacts.sort_unstable_by(ProjectileContact::compare);
    }
}

/// A swept segment parameterized by distance travelled along the projection axis.
struct ProjectileSweep {
    start: Vec2,
    axis_x: f64,
    axis_y: f64,
    length: f64,
}

impl ProjectileSweep {
    fn new(start: Vec2, end: Vec2) -> Self {
        let dx = f64::from(end.x) - f64::from(start.x);
        let dy = f64::from(end.y) - f64::from(start.y);
        let length = (dx * dx + dy * dy).sqrt();
        let (axis_x, axis_y) = if length > 0.0 { (dx / length, dy / length) } else { (0.0, 0.0) };
        Self { start, axis_x, axis_y, length }
    }

    fn first_circle_contact(&self, center: Vec2, radius: f32) -> Option<f64> {
        if !self.length.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return None;
        }
        let x = f64::from(center.x) - f64::from(self.start.x);
        let y = f64::from(center.y) - f64::from(self.start.y);
        let radius_sq = f64::from(radius).powi(2);
        if x * x + y * y < radius_sq {
            return Some(0.0);
        }
        if self.length == 0.0 {
            return None;
        }

        let perpendicular = x * self.axis_y - y * self.axis_x;
        let half_chord_sq = radius_sq - perpendicular * perpendicular;
        if half_chord_sq <= 0.0 {
            return None;
        }
        let along = x * self.axis_x + y * self.axis_y;
        let half_chord = half_chord_sq.sqrt();
        let entry = along - half_chord;
        (entry < self.length && along + half_chord > 0.0).then_some(entry.max(0.0))
    }
}

/// Geometry used by interest scoring after the caller checks the Director faction.
#[inline]
pub(crate) fn director_projectile_boss_contact_time(
    position: Vec2,
    velocity: Vec2,
    lifetime: f32,
    projectile_radius: f32,
    boss_positions: &[Vec2],
    horizon: f32,
) -> Option<f32> {
    if lifetime <= 0.0 {
        return None;
    }
    let duration = lifetime.min(horizon);
    let sweep = ProjectileSweep::new(position, position + velocity * duration);
    let radius = BOSS_BODY_RADIUS + projectile_radius;
    let distance = boss_positions
        .iter()
        .filter_map(|&center| sweep.first_circle_contact(center, radius))
        .min_by(f64::total_cmp)?;
    if distance == 0.0 {
        return Some(0.0);
    }
    Some((distance / sweep.length) as f32 * duration)
}

#[derive(Default)]
pub(crate) struct CombatScratch {
    profiles: Vec<BossCombatProfile>,
    nearby: Vec<usize>,
    projectile_contacts: Vec<ProjectileContact>,
    kamikaze_explosions: Vec<(Vec2, f32, f32)>,
    boss_contact_hits: Vec<(BossSlot, f32, DamageType)>,
    contact_poison_slots: Vec<BossSlot>,
    boss_hits: Vec<(BossSlot, f32, DamageType, Vec2)>,
    director_poison_slots: Vec<BossSlot>,
    corpse_explosions: Vec<(Vec2, f32, f32, Option<PlayerId>)>,
    dropped_gems: Vec<SoulGemEntity>,
    gem_cell_keys: Vec<(u64, usize)>,
    structure_contributions: Vec<(PlayerId, usize)>,
    structure_hits: Vec<(Vec2, f32)>,
    hit_particles: Vec<(Vec2, Tint)>,
    critical_hits: Vec<(Vec2, f32)>,
    chain_lightning_events: Vec<ChainLightning>,
    mortar_explosions: Vec<(Vec2, f32, f32, Option<PlayerId>)>,
    spawned_phantoms: Vec<(Vec2, Option<PlayerId>, f32)>,
    destroyed_events: Vec<(usize, Vec2, u8)>,
    big_xp_picks: Vec<(Vec2, f32)>,
    phylactery_bursts: Vec<(PlayerId, Vec2)>,
}

struct BossCombatProfile {
    slot: BossSlot,
    boss_id: PlayerId,
    pos: Vec2,
    is_invulnerable: bool,
    has_blade_squall: bool,
    has_holy_hammer: bool,
    has_light_bastion: bool,
    has_nether_blaze: bool,
    has_aegis_orbiters: bool,
    has_invincible_bastion: bool,
    has_sacred_scriptures: bool,
    has_infernal_liturgy: bool,
    spell_lifesteal_ratio: f32,
    has_pyromaniac: bool,
    has_soul_feast: bool,
    has_static_core: bool,
    has_ukulele: bool,
    has_calamity_mortar: bool,
    has_soul_harvester: bool,
    tesla_chance: f32,
    crit_chance: f32,
    dmg_mult: f32,
    curse_xp_mult: f32,
}

impl BossCombatProfile {
    fn new(
        slot: BossSlot,
        boss_id: PlayerId,
        pos: Vec2,
        invuln_timer: f32,
        inv: &BossInventory,
    ) -> Self {
        Self {
            slot,
            boss_id,
            pos,
            is_invulnerable: invuln_timer > 0.0,
            has_blade_squall: inv.has_weapon(WeaponType::BladeSquall),
            has_holy_hammer: inv.has_weapon(WeaponType::HolyHammer),
            has_light_bastion: inv.has_weapon(WeaponType::LightBastion),
            has_nether_blaze: inv.has_weapon(WeaponType::NetherBlaze),
            has_aegis_orbiters: inv.has_weapon(WeaponType::AegisOrbiters),
            has_invincible_bastion: inv.has_weapon(WeaponType::InvincibleBastion),
            has_sacred_scriptures: inv.has_weapon(WeaponType::SacredScriptures),
            has_infernal_liturgy: inv.has_weapon(WeaponType::InfernalLiturgy),
            spell_lifesteal_ratio: inv.get_spell_lifesteal_ratio(),
            has_pyromaniac: inv.has_passive(PassiveType::Pyromaniac),
            has_soul_feast: inv.has_weapon(WeaponType::SoulFeast),
            has_static_core: inv.has_passive(PassiveType::StaticCore),
            has_ukulele: inv.has_passive(PassiveType::UkuleleResonance),
            has_calamity_mortar: inv.has_passive(PassiveType::CalamityMortar),
            has_soul_harvester: inv.has_passive(PassiveType::SoulHarvester),
            tesla_chance: inv.get_tesla_chain_chance(),
            crit_chance: inv.get_crit_chance(),
            dmg_mult: inv.get_damage_multiplier(),
            curse_xp_mult: inv.get_curse_stone_xp_multiplier(),
        }
    }

    fn projectile_parry_radius(&self) -> f32 {
        self.orbital_mob_auras().iter()
            .filter_map(|&(enabled, radius, ..)| enabled.then_some(radius))
            .fold(if self.is_invulnerable { 70.0 } else { 0.0 }, f32::max)
    }

    fn parry_spark_color(&self) -> Tint {
        if self.has_infernal_liturgy {
            Tint::Orange
        } else if self.has_light_bastion || self.has_holy_hammer || self.has_sacred_scriptures {
            Tint::Gold
        } else if self.has_aegis_orbiters || self.has_invincible_bastion {
            Tint::AegisParry
        } else {
            Tint::SkyBlue
        }
    }

    fn orbital_mob_auras(&self) -> [(bool, f32, f32, DamageType, f32, f32, bool); 7] {
        [
            (self.has_blade_squall, 85.0, 65.0, DamageType::Physical, 0.35, 180.0, false),
            (self.has_holy_hammer, 88.0, 60.0, DamageType::Holy, 0.25, 0.0, false),
            (self.has_light_bastion, 98.0, 80.0, DamageType::Holy, 0.20, 0.0, true),
            (self.has_aegis_orbiters, 106.0, 70.0, DamageType::Physical, 0.35, 0.0, false),
            (self.has_invincible_bastion, 125.0, 115.0, DamageType::Holy, 0.50, 0.0, false),
            (self.has_sacred_scriptures, 92.0, 55.0, DamageType::Holy, 0.30, 0.0, false),
            (self.has_infernal_liturgy, 115.0, 110.0, DamageType::Fire, 0.50, 0.0, false),
        ]
    }

    fn orbital_structure_auras(&self) -> [(bool, f32, f32, DamageType, f32, bool); 8] {
        [
            (self.has_blade_squall, 85.0, 75.0, DamageType::Physical, 0.35, false),
            (self.has_holy_hammer, 88.0, 70.0, DamageType::Holy, 0.25, false),
            (self.has_light_bastion, 98.0, 90.0, DamageType::Holy, 0.20, true),
            (self.has_nether_blaze, 95.0, 85.0, DamageType::Fire, 0.25, false),
            (self.has_aegis_orbiters, 106.0, 80.0, DamageType::Physical, 0.35, false),
            (self.has_invincible_bastion, 125.0, 110.0, DamageType::Holy, 0.50, false),
            (self.has_sacred_scriptures, 92.0, 65.0, DamageType::Holy, 0.30, false),
            (self.has_infernal_liturgy, 115.0, 120.0, DamageType::Fire, 0.50, false),
        ]
    }
}

fn collect_live_boss_profiles(world: &World, profiles: &mut Vec<BossCombatProfile>) {
    profiles.clear();
    for (index, player) in world.bosses.iter().enumerate() {
        if player.boss_health.is_alive() {
            profiles.push(BossCombatProfile::new(
                index,
                player.id,
                player.boss_pos,
                player.boss_invulnerable_timer,
                &player.boss_inventory,
            ));
        }
    }
}

fn roll_slot_luck(slot: Option<BossSlot>, chance: f32, bosses: &mut BossRoster) -> bool {
    if chance <= 0.0 {
        return false;
    }
    slot.is_some_and(|slot| bosses.boss_inventory[slot].roll_luck(chance))
}

fn heal_boss_slot(slot: Option<BossSlot>, amount: f32, bosses: &mut BossRoster) {
    if !amount.is_finite() || amount <= 0.0 {
        return;
    }
    if let Some(slot) = slot {
        let health = &mut bosses.boss_health[slot];
        if health.is_alive() {
            health.heal(amount);
        }
    }
}

fn boss_slot_resistances(world: &World, slot: BossSlot) -> &Resistances {
    &world.bosses.boss_resistances[slot]
}

fn boss_slot_is_invulnerable(world: &World, slot: BossSlot) -> bool {
    let player = world.bosses.row(slot);
    !player.boss_health.is_alive() || player.boss_invulnerable_timer > 0.0
}

fn apply_pestilence_poison_to_slot(world: &mut World, slot: BossSlot, level: u32, chance_per_lvl: f32, max_chance: f32) {
    if level == 0 {
        return;
    }
    let poison_chance = ((level as f32) * chance_per_lvl).min(max_chance);
    if rand::gen_range(0.0, 1.0) >= poison_chance {
        return;
    }
    let dps = 6.0 + (level as f32) * 2.2;
    let player = world.bosses.row_mut(slot);
    *player.boss_poison_timer = 2.5;
    *player.boss_poison_dps = player.boss_poison_dps.max(dps);
}

#[inline(always)]
fn apply_radial_hit_to_mob(
    mobs: &mut crate::ecs::mobs::MobTable,
    slot: usize,
    center: Vec2,
    radius_sq: f32,
    damage: f32,
    knockback_impulse: f32,
    owner_boss_id: Option<PlayerId>,
) {
    let Some(&pos) = mobs.visible().positions().get(slot) else { return };
    let diff = pos - center;
    let dist_sq = diff.length_squared();
    if dist_sq < radius_sq {
        let mob = mobs.row_mut(slot);
        let applied = mob.health.take_attributed_damage(damage, mob.last_hit_boss_id, owner_boss_id);
        if applied > 0.0 && knockback_impulse > 0.0 && dist_sq > 1.0 && !mob.knockback_immune {
            *mob.vel += (diff / dist_sq.sqrt()) * knockback_impulse;
        }
    }
}

/// Наносит радиальный урон (и опциональный импульс отбрасывания) через SpatialGrid без перебора 20к мобов.
fn apply_radial_mob_burst(
    world: &mut World,
    center: Vec2,
    radius: f32,
    damage: f32,
    knockback_impulse: f32,
    owner_boss_id: Option<PlayerId>,
) {
    let radius_sq = radius * radius;
    if !world.spatial_grid.is_empty() && world.spatial_grid.len() == world.mobs.len() {
        let pad = Vec2::splat(radius);
        let spatial_grid = &world.spatial_grid;
        let mobs = &mut world.mobs;
        spatial_grid.query_aabb_unique(center - pad, center + pad, |mob_idx| {
            apply_radial_hit_to_mob(mobs, mob_idx, center, radius_sq, damage, knockback_impulse, owner_boss_id);
        });
    } else {
        for slot in 0..world.mobs.len() {
            apply_radial_hit_to_mob(&mut world.mobs, slot, center, radius_sq, damage, knockback_impulse, owner_boss_id);
        }
    }
}

fn apply_damage_to_boss_slot(
    presentation: &mut dyn PresentationSink,
    world: &mut World,
    slot: BossSlot,
    mut amount: f32,
    damage_type: DamageType,
    source_kind: DamageSourceKind,
) -> f32 {
    if !amount.is_finite() || amount <= 0.0 || !world.bosses.boss_health[slot].is_alive() {
        return 0.0;
    }

    let (boss_id, boss_pos, has_shroud, barrier_triggered) = {
        let player = world.bosses.row_mut(slot);
        let shroud = player.boss_inventory.has_weapon(WeaponType::BloodEmperorShroud);
        let triggered = if player.boss_inventory.astral_cloak_charges > 0 {
            player.boss_inventory.astral_cloak_charges -= 1;
            true
        } else {
            false
        };
        (*player.id, *player.boss_pos, shroud, triggered)
    };

    if barrier_triggered {
        presentation.push_audio(AudioEvent::Barrier);
        presentation.add_floating_text(boss_pos, format_args!("БАРЬЕР"), Tint::SkyBlue, 1.0);
        if has_shroud {
            presentation.spawn_particles(boss_pos, 35, Tint::Red, 220.0);
            apply_radial_mob_burst(world, boss_pos, 220.0, 200.0, 0.0, Some(boss_id));
        }
        return 0.0;
    }

    if has_shroud {
        amount = amount.min(12.0);
        presentation.spawn_particles(boss_pos, 15, Tint::Maroon, 150.0);
        apply_radial_mob_burst(world, boss_pos, 150.0, 75.0, 0.0, Some(boss_id));
    }

    // Use the same HP debit for the tally and the optional number, never
    // the pre-barrier estimate (also covers the shroud cap and overkill).
    let applied = world.bosses.row_mut(slot).apply_damage(amount, damage_type, source_kind);
    world.total_damage_dealt_to_boss += applied;
    applied
}

pub fn update_combat(world: &mut World, dt: f32) {
    update_combat_with_presentation(&mut NoPresentation, world, dt)
}

pub fn update_combat_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, dt: f32) {
    if world.spatial_grid.len() != world.mobs.len() {
        #[cfg(feature = "allocation-profile")]
        let _timing = scope(Section::SpatialRepair);
        world.rebuild_spatial_grid();
    }

    let mut scratch = std::mem::take(&mut world.scratch.combat);
    collect_live_boss_profiles(world, &mut scratch.profiles);
    let pestilence_lvl = world.directors.first().map_or(0, |d| d.grade_pestilence);

    resolve_mob_contacts(presentation, world, &mut scratch, dt, pestilence_lvl);
    resolve_structure_contacts(presentation, world, &mut scratch, dt);
    resolve_kamikaze_explosions(presentation, world, &mut scratch);

    apply_queued_damage(presentation, world, &mut scratch);
    resolve_projectile_contacts(presentation, world, &mut scratch, pestilence_lvl);
    apply_chain_lightning(presentation, world, &mut scratch);
    apply_mortar_explosions(presentation, world, &mut scratch);
    // The last swept segment can hit before the projectile's lifetime runs out.
    expire_projectiles(world, dt);

    collect_mob_deaths_and_drops(presentation, world, &mut scratch);
    collect_structure_deaths_and_rewards(presentation, world, &mut scratch);
    // Secondary deaths caused here are collected by the next combat tick.
    apply_corpse_explosions(presentation, world, &mut scratch);
    distribute_gem_xp_and_level_ups(presentation, world, &mut scratch);
    apply_phylactery_revives(presentation, world, &mut scratch);

    if world.spatial_grid.len() != world.mobs.len() {
        #[cfg(feature = "allocation-profile")]
        let _timing = scope(Section::SpatialRepair);
        world.rebuild_spatial_grid();
    }
    scratch.profiles.clear();
    scratch.nearby.clear();
    scratch.projectile_contacts.clear();
    world.scratch.combat = scratch;
}

fn is_reward_structure(st_type: u8) -> bool {
    crate::content::structures::is_altar_structure_type(st_type)
        || st_type == crate::content::structures::STRUCTURE_OBELISK
}

fn resolve_mob_contacts(presentation: &mut dyn PresentationSink, world: &mut World, scratch: &mut CombatScratch, dt: f32, pestilence_lvl: u32) {
    let CombatScratch {
        profiles, nearby, kamikaze_explosions, boss_contact_hits, contact_poison_slots, ..
    } = scratch;
    let mut contact_kamikaze_blast = false;
    let mut orbit_hits = 0u8;
    for profile in profiles.iter() {
        let auras = profile.orbital_mob_auras();
        let outer_orbit_sq = auras.iter()
            .filter(|lane| lane.0)
            .map(|lane| lane.1 * lane.1)
            .reduce(|outer, radius_sq| {
                // The individual lanes reject only on >=, including unordered values.
                if outer.is_nan() || radius_sq.is_nan() { f32::NAN } else { outer.max(radius_sq) }
            });
        // Enraged hero radius can reach 160; retain the old narrow-phase
        // orbital checks rather than applying this reach to area effects.
        world.spatial_grid.query_nearby_into(profile.pos, contact_reach(17, 160.), nearby);
        for &idx in nearby.iter() {
            let visible = world.mobs.visible();
            let Some(&pos) = visible.positions().get(idx) else { continue };
            if !visible.health()[idx].is_alive() {
                continue;
            }
            let dist_sq = pos.distance_squared(profile.pos);
            let collision_dist = contact_reach(visible.tiers()[idx], visible.radii()[idx]);
            let touches = dist_sq < collision_dist * collision_dist;
            let reaches_orbit = outer_orbit_sq.is_some_and(|outer| {
                !matches!(dist_sq.partial_cmp(&outer), Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal))
            });
            if !touches && !reaches_orbit {
                continue;
            }

            let mob = world.mobs.row_mut(idx);
            if touches {
                if mob.tier == 5 {
                    kamikaze_explosions.push((mob.pos, 220.0, 95.0));
                    mob.health.take_damage(9999.0);
                    contact_kamikaze_blast = true;
                } else if !profile.is_invulnerable {
                    let packet = DamagePacket::boss(
                        Some(mob.id),
                        mob.damage * dt,
                        DamageType::Physical,
                        0.0,
                    );
                    let res = &world.bosses.boss_resistances[profile.slot];
                    let actual_dmg = res.calculate_damage(&packet, false);
                    boss_contact_hits.push((profile.slot, actual_dmg, packet.damage_type));
                    if pestilence_lvl > 0 {
                        contact_poison_slots.push(profile.slot);
                    }
                    if mob.tier == 1 {
                        world.bosses.boss_vel[profile.slot] *= 0.98;
                    }
                }
            }

            for (lane, (enabled, rad, dps, dmg_type, pen, kb, lifesteal)) in auras.into_iter().enumerate() {
                if !mob.health.is_alive() {
                    break;
                }
                if !enabled || dist_sq >= rad * rad {
                    continue;
                }
                let packet = DamagePacket::mob(
                    Some(0),
                    idx,
                    mob.id,
                    dps * dt * profile.dmg_mult,
                    dmg_type,
                    pen,
                )
                .with_owner(Some(profile.boss_id));
                let dmg = mob.resistances.calculate_damage(&packet, mob.is_undead);
                let applied = mob.health.take_attributed_damage(dmg, mob.last_hit_boss_id, Some(profile.boss_id));
                if applied > 0.0 { orbit_hits |= 1 << lane; }
                if kb > 0.0 && !mob.knockback_immune {
                    let push_dir = (mob.pos - profile.pos).normalize_or_zero();
                    *mob.knockback_vel += push_dir * kb;
                }
                if lifesteal {
                    heal_boss_slot(
                        Some(profile.slot),
                        applied * 0.05,
                        &mut world.bosses,
                    );
                }
            }
        }
    }

    for (slot, actual_dmg, dmg_type) in boss_contact_hits.drain(..) {
        apply_damage_to_boss_slot(presentation, world, slot, actual_dmg, dmg_type, DamageSourceKind::Melee);
    }
    for slot in contact_poison_slots.drain(..) {
        apply_pestilence_poison_to_slot(world, slot, pestilence_lvl, 0.05, 0.40);
    }

    emit_orbits(presentation, orbit_hits, false);
    if contact_kamikaze_blast {
        presentation.push_audio(AudioEvent::Kamikaze05);
    }
}

// Layout mirrors BossCombatProfile::orbital_*_auras. Structures have
// one extra passive aura (NetherBlaze), already covered by the cast.
fn emit_orbits(presentation: &mut dyn PresentationSink, hits: u8, structure: bool) {
    use AudioEvent::*;
    if hits == 0 || !presentation.enabled() { return; }
    let keys = [BladeSquall, HolyHammer, LightBastion, AegisOrbiters,
                InvincibleBastion, SacredScriptures, InfernalLiturgy];
    for (i, key) in keys.into_iter().enumerate() {
        let lane = if structure && i >= 3 { i + 1 } else { i };
        if hits & (1 << lane) != 0 { presentation.push_audio(key); }
    }
}

fn structure_accepts_boss_damage(structures: &crate::ecs::structures::StructureTable, slot: usize) -> bool {
    structures.health[slot].is_alive()
        && crate::content::structures::boss_can_damage_kind(structures.structure_type[slot], structures.is_active[slot])
}

fn resolve_structure_contacts(presentation: &mut dyn PresentationSink, world: &mut World, scratch: &mut CombatScratch, dt: f32) {
    let CombatScratch { profiles, structure_contributions, .. } = scratch;
    let mut orbit_hits = 0u8;
    for profile in profiles.iter() {
        let auras = profile.orbital_structure_auras();
        // The furthest enabled lane is a rejection gate only. Lane order and
        // health are still read live when the selected structure takes damage.
        let Some(outer) = auras.iter().filter(|lane| lane.0).map(|lane| lane.1).reduce(f32::max) else {
            continue;
        };
        let structures = &mut world.structures;
        for slot in 0..structures.len() {
            if !structure_accepts_boss_damage(structures, slot) {
                continue;
            }
            let dist_sq = structures.pos[slot].distance_squared(profile.pos);
            let radius = structures.radius[slot];
            // Authored structures have non-negative radii. Leave unusual
            // values to the original per-lane predicate rather than normalizing them.
            let extent = outer + radius;
            if radius >= 0.0 && dist_sq >= extent * extent {
                continue;
            }
            let st = structures.row_mut(slot);
            for (lane, (enabled, rad, dps, dmg_type, pen, lifesteal)) in auras.into_iter().enumerate() {
                if !st.health.is_alive() {
                    break;
                }
                let threshold = rad + radius;
                if !enabled || dist_sq >= threshold * threshold {
                    continue;
                }
                let packet = DamagePacket::structure(Some(0), *st.id, dps * dt, dmg_type, pen)
                    .with_owner(Some(profile.boss_id));
                let dmg = st.resistances.calculate_damage(&packet, false);
                let applied = st.health.take_damage(dmg);
                if applied > 0.0 { orbit_hits |= 1 << lane; }
                if is_reward_structure(*st.structure_type) && applied > 0.0 {
                    structure_contributions.push((profile.boss_id, *st.id));
                }
                if lifesteal {
                    heal_boss_slot(
                        Some(profile.slot),
                        applied * 0.05,
                        &mut world.bosses,
                    );
                }
            }
        }
    }
    emit_orbits(presentation, orbit_hits, true);
    for (boss_id, st_id) in structure_contributions.drain(..) {
        world.record_structure_contribution_for(boss_id, st_id);
    }
}

fn resolve_kamikaze_explosions(presentation: &mut dyn PresentationSink, world: &mut World, scratch: &mut CombatScratch) {
    let CombatScratch { profiles, nearby, kamikaze_explosions, .. } = scratch;
    for (exp_pos, exp_damage, exp_radius) in kamikaze_explosions.drain(..) {
        presentation.shake_screen(12.0);
        presentation.spawn_particles(exp_pos, 45, Tint::Red, 220.0);
        presentation.spawn_particles(exp_pos, 25, Tint::Orange, 180.0);

        let exp_rad_sq = exp_radius * exp_radius;
        for profile in profiles.iter() {
            if !profile.is_invulnerable && exp_pos.distance_squared(profile.pos) < exp_rad_sq {
                let packet = DamagePacket::boss(None, exp_damage, DamageType::Fire, 0.25);
                let actual_dmg =
                    boss_slot_resistances(world, profile.slot).calculate_damage(&packet, false);
                let applied = apply_damage_to_boss_slot(presentation,
                    world,
                    profile.slot,
                    actual_dmg,
                    packet.damage_type,
                    DamageSourceKind::Hazard,
                );
                if applied > 0.0 {
                    presentation.damage(profile.pos, applied, DamageNotice::BossExplosion);
                }
            }
        }

        // Взрыв также наносит урон окружающим мобам
        world.spatial_grid.query_nearby_into(exp_pos, exp_radius, nearby);
        for &idx in nearby.iter() {
            if world.mobs.visible().positions().get(idx)
                .is_some_and(|pos| pos.distance_squared(exp_pos) < exp_rad_sq)
                && !world.mobs.resistances()[idx].is_immune_to(DamageType::Fire)
            {
                world.mobs.row_mut(idx).health.take_damage(exp_damage * 0.5);
            }
        }
    }
}

fn apply_queued_damage(presentation: &mut dyn PresentationSink, world: &mut World, scratch: &mut CombatScratch) {
    let CombatScratch { structure_contributions, structure_hits, .. } = scratch;
    let mut queue = std::mem::take(&mut world.damage_queue);
    let mut drains = std::mem::take(&mut world.scratch.damage_drains);
    let mut active_drain = drains.iter_mut().peekable();
    let presentation_enabled = presentation.enabled();

    for (packet_index, packet) in queue.drain(..).enumerate() {
        match packet.target {
            DamageTarget::Boss => {
                let slot = packet
                    .owner_boss_id
                    .and_then(|id| world.bosses.index_of(id))
                    .unwrap_or(0);
                if !boss_slot_is_invulnerable(world, slot) {
                    let actual_dmg =
                        boss_slot_resistances(world, slot).calculate_damage(&packet, false);
                    let source_kind = if packet.source_id.is_none() {
                        DamageSourceKind::Hazard
                    } else {
                        DamageSourceKind::Melee
                    };
                    apply_damage_to_boss_slot(presentation, world, slot, actual_dmg, packet.damage_type, source_kind);
                }
            }
            DamageTarget::Mob { index, id } => {
                // The packed index is tick-local. Only an exact ID match may receive damage.
                if let Some(slot) = world.mobs.resolve(index, id) {
                    let mob = world.mobs.row_mut(slot);
                    let actual_dmg = mob.resistances.calculate_damage(&packet, mob.is_undead);
                    let applied = mob.health.take_attributed_damage(actual_dmg, mob.last_hit_boss_id, packet.owner_boss_id);
                    if let Some(drain) = active_drain.peek_mut() && drain.packets.contains(&packet_index) {
                        drain.healing += applied * drain.ratio;
                    }
                }
            }
            DamageTarget::Structure { id } => {
                let structures = &mut world.structures;
                if let Some(slot) = structures.id.iter().enumerate().find_map(|(slot, &candidate)| {
                    (id == candidate && structure_accepts_boss_damage(structures, slot)).then_some(slot)
                }) {
                    let st = structures.row_mut(slot);
                    let actual_dmg = st.resistances.calculate_damage(&packet, false);
                    let applied = st.health.take_damage(actual_dmg);
                    if is_reward_structure(*st.structure_type) && applied > 0.0 {
                        if let Some(owner_id) = packet.owner_boss_id {
                            structure_contributions.push((owner_id, *st.id));
                        }
                    }
                    if presentation_enabled {
                        structure_hits.push((*st.pos, actual_dmg));
                    }
                }
            }
        }
        if active_drain.peek().is_some_and(|drain| packet_index + 1 == drain.packets.end) {
            let drain = active_drain.next().unwrap();
            let slot = world.bosses.index_of(drain.owner);
            heal_boss_slot(slot, drain.healing.min(drain.cap), &mut world.bosses);
        }
    }
    drains.clear();
    world.scratch.damage_drains = drains;
    if world.damage_queue.is_empty() {
        world.damage_queue = queue;
    }
    for (owner_id, st_id) in structure_contributions.drain(..) {
        world.record_structure_contribution_for(owner_id, st_id);
    }
    for (pos, damage) in structure_hits.drain(..) {
        presentation.damage(pos, damage, DamageNotice::StructureQueued);
    }
}

/// The broad phase never needs damage, ownership, equipment or steering state.
struct ProjectileContactGeometry {
    start: Vec2,
    end: Vec2,
    radius: f32,
    pierce: u8,
}

fn select_projectile_contacts(
    geometry: ProjectileContactGeometry,
    spatial_grid: &SpatialGrid,
    mobs: &VisibleMobs,
    structures: &crate::ecs::structures::StructureTable,
    max_mob_radius: f32,
    contacts: &mut Vec<ProjectileContact>,
) {
    let sweep = ProjectileSweep::new(geometry.start, geometry.end);
    contacts.clear();
    let positions = mobs.positions();
    let health = mobs.health();
    let radii = mobs.radii();
    let ids = mobs.ids();
    spatial_grid.query_segment_thick(
        geometry.start,
        geometry.end,
        geometry.radius + max_mob_radius,
        |index| {
            let Some(&pos) = positions.get(index).filter(|_| health[index].is_alive()) else {
                return;
            };
            let Some(distance) = sweep.first_circle_contact(pos, radii[index] + geometry.radius) else {
                return;
            };
            contacts.push(ProjectileContact {
                distance,
                id: ids[index],
                target: ProjectileTarget::Mob(index),
            });
        },
    );
    for index in 0..structures.len() {
        if !structure_accepts_boss_damage(structures, index) {
            continue;
        }
        if let Some(distance) = sweep.first_circle_contact(structures.pos[index], structures.radius[index] + geometry.radius) {
            contacts.push(ProjectileContact {
                distance,
                id: structures.id[index],
                target: ProjectileTarget::Structure(index),
            });
        }
    }

    // Only the first pierce contacts can consume this projectile.
    keep_first_projectile_contacts(contacts, usize::from(geometry.pierce));
}

fn resolve_projectile_contacts(presentation: &mut dyn PresentationSink, world: &mut World, scratch: &mut CombatScratch, pestilence_lvl: u32) {
    let CombatScratch {
        profiles, projectile_contacts, boss_hits, director_poison_slots,
        structure_contributions, structure_hits, hit_particles, critical_hits,
        chain_lightning_events, mortar_explosions, ..
    } = scratch;
    let presentation_enabled = presentation.enabled();
    let mut deflected = false;
    {
        let projectiles = &mut world.projectiles;
        let spatial_grid = &world.spatial_grid;
        let mobs = &mut world.mobs;
        let structures = &mut world.structures;
        let bosses = &mut world.bosses;

        let mut max_mob_radius = None;
        for slot in 0..projectiles.len() {
            let pierce = projectiles.pierce[slot];
            if projectiles.lifetime[slot] <= 0.0 || pierce == 0 {
                continue;
            }

            let faction = projectiles.faction[slot];
            if faction == Faction::Boss {
                let max_mob_radius = *max_mob_radius.get_or_insert_with(|| {
                    mobs.visible().radii().iter().copied().fold(0.0f32, f32::max)
                });
                let geometry = ProjectileContactGeometry {
                    start: projectiles.prev_pos[slot],
                    end: projectiles.pos[slot],
                    radius: projectiles.radius[slot],
                    pierce,
                };
                // Select and resolve one slot at a time so each projectile sees
                // the health changes made by earlier projectiles in table order.
                select_projectile_contacts(geometry, spatial_grid, mobs.visible(), structures, max_mob_radius, projectile_contacts);
                if projectile_contacts.is_empty() {
                    continue;
                }

                let owner_id = projectiles.owner_boss_id[slot];
                let owner_slot = owner_id.and_then(|id| bosses.index_of(id));
                let owner_profile = owner_id.and_then(|id| profiles.iter().find(|p| p.boss_id == id));
                let crit_chance = owner_profile.map_or(0.0, |p| p.crit_chance);
                let damage = projectiles.damage[slot];
                let damage_type = projectiles.damage_type[slot];
                let armor_penetration = projectiles.armor_penetration[slot];
                let source_weapon = projectiles.source_weapon[slot];
                for contact in projectile_contacts.iter() {
                    projectiles.pierce[slot] -= 1;
                    if projectiles.pierce[slot] > 0 {
                        projectiles.homing_strength[slot] = 0.0;
                    }
                    match contact.target {
                        ProjectileTarget::Mob(idx) => {
                            let mob = mobs.row_mut(idx);
                            let is_crit = crit_chance > 0.0
                                && roll_slot_luck(owner_slot, crit_chance, bosses);
                            let base_damage = if is_crit { damage * 2.0 } else { damage };

                            let packet = DamagePacket::mob(
                                Some(0),
                                idx,
                                mob.id,
                                base_damage,
                                damage_type,
                                armor_penetration,
                            )
                            .with_owner(owner_id);
                            let actual_dmg = mob.resistances.calculate_damage(&packet, mob.is_undead);
                            let applied = mob.health.take_attributed_damage(actual_dmg, mob.last_hit_boss_id, owner_id);

                            if is_crit && presentation_enabled {
                                hit_particles.push((mob.pos, Tint::Gold));
                                critical_hits.push((mob.pos, actual_dmg));
                            }

                            if let Some(op) = owner_profile {
                                // Цепные молнии от пассивок владельца: Катушка Теслы и Статическое Ядро
                                if op.tesla_chance > 0.0
                                    && roll_slot_luck(owner_slot, op.tesla_chance, bosses)
                                {
                                    let targets = if op.has_static_core { 6 } else { 3 };
                                    chain_lightning_events.push(ChainLightning {
                                        start_pos: mob.pos,
                                        initial_target_id: mob.id,
                                        max_jumps: targets,
                                        jump_radius: 230.0,
                                        damage: 38.0 * op.dmg_mult,
                                        owner_id,
                                    });
                                }

                                // Резонанс Укулеле владельца: 25% шанс электро-цепочки на 4 цели
                                if op.has_ukulele
                                    && roll_slot_luck(owner_slot, 0.25, bosses)
                                {
                                    chain_lightning_events.push(ChainLightning {
                                        start_pos: mob.pos,
                                        initial_target_id: mob.id,
                                        max_jumps: 4,
                                        jump_radius: 190.0,
                                        damage: 35.0 * op.dmg_mult,
                                        owner_id,
                                    });
                                }

                                // Мортира Бедствия владельца: взрыв 55px при прямом попадании (50% урона)
                                if op.has_calamity_mortar {
                                    mortar_explosions.push((mob.pos, 55.0, damage * 0.5, owner_id));
                                }

                                // Оккультная Призма лечит за HP, снятые прямым попаданием.
                                if op.spell_lifesteal_ratio > 0.0 {
                                    heal_boss_slot(owner_slot, applied * op.spell_lifesteal_ratio, bosses);
                                }

                                // Вампиризм огня от Сердца Пироманта (8%)
                                if op.has_pyromaniac && damage_type == DamageType::Fire {
                                    heal_boss_slot(owner_slot, applied * 0.08, bosses);
                                }
                            }

                            // Оружие: Цепная Молния (ChainLightning) — прыгает на 3 цели
                            if source_weapon == Some(WeaponType::ChainLightning) {
                                chain_lightning_events.push(ChainLightning {
                                    start_pos: mob.pos,
                                    initial_target_id: mob.id,
                                    max_jumps: 3,
                                    jump_radius: 200.0,
                                    damage: actual_dmg * 0.75,
                                    owner_id,
                                });
                            }

                            // Оружие (Эволюция): Гнев Бури (StormGodWrath) — разряд на 6 целей
                            if source_weapon == Some(WeaponType::StormGodWrath) {
                                chain_lightning_events.push(ChainLightning {
                                    start_pos: mob.pos,
                                    initial_target_id: mob.id,
                                    max_jumps: 6,
                                    jump_radius: 260.0,
                                    damage: actual_dmg * 1.0,
                                    owner_id,
                                });
                            }

                            // Вампиризм от Кровавой Жатвы (BloodHarvest): 20% владельцу
                            if source_weapon == Some(WeaponType::BloodHarvest) {
                                heal_boss_slot(owner_slot, applied * 0.20, bosses);
                            }

                            // Отбрасывание моба
                            if !mob.knockback_immune {
                                let push_dir = projectiles.vel[slot].normalize_or_zero();
                                *mob.knockback_vel += push_dir * 120.0;
                            }

                            // Эффекты урона
                            match damage_type {
                                DamageType::Ice => {
                                    if !mob.resistances.is_immune_to(DamageType::Ice) {
                                        mob.status.apply_slow(2.5, 0.5);
                                    }
                                }
                                DamageType::Fire if !mob.resistances.is_immune_to(DamageType::Fire) => {
                                    mob.status.apply_burn_from(3.0, damage * 0.3, owner_id);
                                }
                                DamageType::Poison if !mob.resistances.is_immune_to(DamageType::Poison) => {
                                    mob.status.apply_poison_from(3.5, damage * 0.4, owner_id);
                                }
                                _ => {}
                            }

                            // Сохраняем частицы для спавна
                            let hit_color = match damage_type {
                                DamageType::Holy => Tint::Gold,
                                DamageType::Ice => Tint::SkyBlue,
                                DamageType::Fire => Tint::Orange,
                                DamageType::Poison => Tint::Green,
                                _ => Tint::White,
                            };
                            if presentation_enabled {
                                hit_particles.push((mob.pos, hit_color));
                            }
                        }
                        ProjectileTarget::Structure(idx) => {
                            let st = structures.row_mut(idx);
                            let packet = DamagePacket::structure(
                                Some(0),
                                *st.id,
                                damage,
                                damage_type,
                                armor_penetration,
                            )
                            .with_owner(owner_id);
                            let actual_dmg = st.resistances.calculate_damage(&packet, false);
                            let applied = st.health.take_damage(actual_dmg);
                            if is_reward_structure(*st.structure_type) && applied > 0.0 {
                                if let Some(oid) = owner_id {
                                    structure_contributions.push((oid, *st.id));
                                }
                            }
                            if presentation_enabled {
                                hit_particles.push((*st.pos, Tint::Purple));
                                structure_hits.push((*st.pos, actual_dmg));
                            }
                        }
                    }
                }
            } else if faction == Faction::Director {
                let end = projectiles.pos[slot];
                let sweep = ProjectileSweep::new(projectiles.prev_pos[slot], end);
                let body_radius = BOSS_BODY_RADIUS + projectiles.radius[slot];
                let hit = profiles.iter().filter_map(|profile| {
                    let parry = sweep.first_circle_contact(profile.pos, profile.projectile_parry_radius());
                    let body = sweep.first_circle_contact(profile.pos, body_radius);
                    match (parry, body) {
                        (Some(parry), Some(body)) if parry <= body => Some((parry, true, profile)),
                        (_, Some(body)) => Some((body, false, profile)),
                        (Some(parry), None) => Some((parry, true, profile)),
                        (None, None) => None,
                    }
                }).min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.2.boss_id.cmp(&b.2.boss_id)));

                if let Some((_, parried, profile)) = hit {
                    projectiles.lifetime[slot] = 0.0;
                    projectiles.pierce[slot] = 0;
                    if parried {
                        deflected = true;
                        if presentation_enabled {
                            hit_particles.push((end, profile.parry_spark_color()));
                        }
                    } else if !profile.is_invulnerable {
                        let packet = DamagePacket::boss(
                            Some(projectiles.id[slot]),
                            projectiles.damage[slot],
                            projectiles.damage_type[slot],
                            projectiles.armor_penetration[slot],
                        );
                        let res = &bosses.boss_resistances[profile.slot];
                        let actual_dmg = res.calculate_damage(&packet, false);
                        boss_hits.push((profile.slot, actual_dmg, packet.damage_type, profile.pos));
                        if pestilence_lvl > 0 {
                            director_poison_slots.push(profile.slot);
                        }
                    }
                }
            }
        }
    }

    for (owner_id, st_id) in structure_contributions.drain(..) {
        world.record_structure_contribution_for(owner_id, st_id);
    }

    if deflected { presentation.push_audio(AudioEvent::Parry); }
    // Применяем всплывающий урон по структурам и криты
    for (pos, damage) in structure_hits.drain(..) {
        presentation.damage(pos, damage, DamageNotice::StructureProjectile);
    }
    for (pos, damage) in critical_hits.drain(..) {
        presentation.damage(pos, damage, DamageNotice::Critical);
    }

    // Применяем собранные эффекты по боссам, яд Директора и частицы
    for (slot, actual_dmg, dmg_type, hit_pos) in boss_hits.drain(..) {
        let applied = apply_damage_to_boss_slot(presentation, world, slot, actual_dmg, dmg_type, DamageSourceKind::Ranged);
        if presentation.enabled() {
            if applied > 0.0 {
                presentation.damage(hit_pos, applied, DamageNotice::BossProjectile);
            }
            presentation.spawn_particles(hit_pos, 8, Tint::Red, 70.0);
        }
    }
    for slot in director_poison_slots.drain(..) {
        apply_pestilence_poison_to_slot(world, slot, pestilence_lvl, 0.08, 0.50);
    }
    for (pos, hit_color) in hit_particles.drain(..) {
        if !presentation.enabled() {
            break;
        }
        presentation.cue(Cue::HitSpark { pos, tint: hit_color });
    }
}

fn apply_chain_lightning(presentation: &mut dyn PresentationSink, world: &mut World, scratch: &mut CombatScratch) {
    let CombatScratch { nearby, chain_lightning_events, .. } = scratch;
    let mut jumped = false;
    for event in chain_lightning_events.drain(..) {
        let mut hit_ids = [0usize; 16];
        let mut hit_count = 1usize;
        hit_ids[0] = event.initial_target_id;
        let mut curr_pos = event.start_pos;

        for _ in 0..event.max_jumps {
            world.spatial_grid.query_nearby_into(curr_pos, event.jump_radius, nearby);
            let mut best_target = None;
            let mut min_d_sq = event.jump_radius * event.jump_radius;

            // Read live columns on every jump. Strict distance comparison keeps the
            // first equally close candidate in grid order; only the winner needs MobMut.
            let mobs = world.mobs.visible();
            let positions = mobs.positions();
            let health = mobs.health();
            let ids = mobs.ids();
            for &idx in nearby.iter() {
                let Some(&pos) = positions.get(idx) else { continue };
                let d_sq = pos.distance_squared(curr_pos);
                if d_sq < min_d_sq && health[idx].is_alive() && !hit_ids[..hit_count].contains(&ids[idx]) {
                    min_d_sq = d_sq;
                    best_target = Some((ids[idx], pos, idx));
                }
            }

            if let Some((t_id, t_pos, idx)) = best_target {
                if hit_count < hit_ids.len() {
                    hit_ids[hit_count] = t_id;
                    hit_count += 1;
                }
                if presentation.enabled() {
                    world.emit_lightning_arc(curr_pos, t_pos, crate::ecs::world::LIGHTNING_ARC_LIFETIME);
                    jumped = true;
                }
                if let Some(target_mob) = world.mobs.get_mut(idx) {
                    // Every jump carries the source Boss ID. A lethal jump credits that Boss's
                    // on-kill effects while gem XP still goes through the team's regular pickup.
                    let packet = DamagePacket::mob(
                        Some(0),
                        idx,
                        t_id,
                        event.damage,
                        DamageType::True,
                        0.8,
                    )
                    .with_owner(event.owner_id);
                    let dmg = target_mob.resistances.calculate_damage(&packet, target_mob.is_undead);
                    target_mob.health.take_attributed_damage(dmg, target_mob.last_hit_boss_id, event.owner_id);
                    if !target_mob.knockback_immune {
                        let push_dir = (t_pos - curr_pos).normalize_or_zero();
                        *target_mob.knockback_vel += push_dir * 90.0;
                    }
                }
                curr_pos = t_pos;
            } else {
                break;
            }
        }
    }
    if jumped { presentation.push_audio(AudioEvent::ChainJump); }
}

fn apply_mortar_explosions(presentation: &mut dyn PresentationSink, world: &mut World, scratch: &mut CombatScratch) {
    let CombatScratch { nearby, mortar_explosions, .. } = scratch;
    if !mortar_explosions.is_empty() {
        presentation.push_audio(AudioEvent::Mortar);
    }
    for (exp_pos, exp_rad, exp_dmg, owner_id) in mortar_explosions.drain(..) {
        presentation.spawn_particles(exp_pos, 16, Tint::Orange, exp_rad);
        world.spatial_grid.query_nearby_into(exp_pos, exp_rad, nearby);
        let exp_rad_sq = exp_rad * exp_rad;
        for &idx in nearby.iter() {
            let visible = world.mobs.visible();
            if visible.positions().get(idx)
                .is_some_and(|pos| pos.distance_squared(exp_pos) < exp_rad_sq)
                && visible.health()[idx].is_alive()
            {
                let mob = world.mobs.row_mut(idx);
                let packet = DamagePacket::mob(
                    Some(0),
                    idx,
                    mob.id,
                    exp_dmg,
                    DamageType::Fire,
                    0.4,
                )
                .with_owner(owner_id);
                let dmg = mob.resistances.calculate_damage(&packet, mob.is_undead);
                mob.health.take_attributed_damage(dmg, mob.last_hit_boss_id, owner_id);
            }
        }
    }
}

fn expire_projectiles(world: &mut World, dt: f32) {
    let shots = &mut world.projectiles;
    for lifetime in shots.lifetime.iter_mut() {
        *lifetime -= dt;
        if *lifetime <= 1e-4 {
            *lifetime = 0.0;
        }
    }
    shots.retain_by(|shots, slot| shots.lifetime[slot] > 0.0 && shots.pierce[slot] > 0);
}

fn collect_mob_deaths_and_drops(presentation: &mut dyn PresentationSink, world: &mut World, scratch: &mut CombatScratch) {
    let CombatScratch { profiles, dropped_gems, corpse_explosions, spawned_phantoms, .. } = scratch;
    debug_assert!(world.damage_queue.is_empty(), "queued mob targets must be drained before mob compaction");
    let prev_mob_len = world.mobs.len();
    let max_curse_xp_mult = profiles
        .iter()
        .map(|p| p.curse_xp_mult)
        .fold(1.0f32, f32::max);

    {
        let mobs = &mut world.mobs;
        let bosses = &mut world.bosses;

        mobs.remove_dead_with(|mob| {
            if presentation.enabled() {
                presentation.mob_defeated(mob.pos, mob.radius, mob.id);
            }
            let killer_id = mob.last_hit_boss_id;
            let killer_slot = killer_id
                .and_then(|id| bosses.index_of(id));
            let killer_profile = killer_id
                .and_then(|id| profiles.iter().find(|p| p.boss_id == id));

            // Пассивка "Жатва Душ" владельца последнего удара
            if let Some(kp) = killer_profile {
                if kp.has_soul_harvester
                    && roll_slot_luck(killer_slot, 0.20, bosses)
                {
                    spawned_phantoms.push((mob.pos, killer_id, kp.dmg_mult));
                }

                // Эволюция "Пекло Преисподней": Взрыв трупов горящих врагов владельца
                if kp.has_nether_blaze
                    && !mob.resistances.is_immune_to(DamageType::Fire)
                    && (mob.status.burn_timer > 0.0 || mob.status.burned_this_tick)
                {
                    corpse_explosions.push((mob.pos, 55.0, 75.0, killer_id));
                }
            }

            // Шанс дропа особого артефакта "Магнит" (1.5%, а с элиты 8%)
            let magnet_chance = if mob.is_elite { 0.08 } else { 0.015 };
            let is_magnet = rand::gen_range(0.0, 1.0) < magnet_chance;

            let mut xp_value = match mob.tier {
                1 => 3.6,
                2 => 9.0,
                3 => 20.0,
                4 => 58.0,
                5 => 72.0,
                6 => 108.0,
                7 => 190.0,
                _ => 540.0,
            };

            if mob.is_elite {
                xp_value *= 2.5;
            }

            let curse_xp_mult = killer_profile.map_or(max_curse_xp_mult, |p| p.curse_xp_mult);
            xp_value *= curse_xp_mult;

            if killer_profile.is_some_and(|p| p.has_soul_feast) {
                heal_boss_slot(killer_slot, 3.5, bosses);
                xp_value *= 1.25;
            }

            for player in bosses.iter_mut() {
                let martyr_level = player.boss_inventory.get_passive_level(PassiveType::MartyrVanguard);
                if martyr_level > 0 && player.boss_health.is_alive() {
                    player.boss_health.heal(1.5 * martyr_level as f32);
                }
            }

            // Высокоуровневые титаны (Тир 8 Жнецы) дропают триплет гигантских сияющих кристаллов!
            if mob.tier == 8 || mob.tier == 16 {
                // Reserve three gem IDs per source entity, including single drops.
                let chunk = xp_value / 3.0;
                for k in 0..3 {
                    let angle = (k as f32) * 2.0944;
                    let offset = glam::Vec2::new(angle.cos(), angle.sin()) * 26.0;
                    dropped_gems.push(SoulGemEntity {
                        id: mob.id * 3 + k,
                        pos: mob.pos + offset,
                        xp_value: chunk,
                        is_magnet: k == 0 && is_magnet,
                    });
                }
            } else {
                dropped_gems.push(SoulGemEntity {
                    id: mob.id * 3,
                    pos: mob.pos,
                    xp_value,
                    is_magnet,
                });
            }
        });
    }

    if world.mobs.len() != prev_mob_len {
        // Немедленно перестраиваем SpatialGrid после удаления мертвых мобов,
        // чтобы взрывы трупов и эгида в этом же тике использовали актуальные индексы.
        #[cfg(feature = "allocation-profile")]
        let _timing = scope(Section::SpatialRepair);
        world.rebuild_spatial_grid();
    }

    // Призыв призраков от пассивки "Жатва Душ" (SoulHarvester)
    if !spawned_phantoms.is_empty() { presentation.push_audio(AudioEvent::HarvestSoul); }
    for (p_pos, owner_id, owner_dmg_mult) in spawned_phantoms.drain(..) {
        let angle = rand::gen_range(0.0, std::f32::consts::PI * 2.0);
        let dir = Vec2::new(angle.cos(), angle.sin());
        let pid = world.alloc_id();
        world.projectiles.push(crate::ecs::world::ProjectileEntity {
            id: pid,
            pos: p_pos,
            prev_pos: p_pos,
            vel: dir * 320.0,
            damage: 42.0 * owner_dmg_mult,
            damage_type: DamageType::True,
            armor_penetration: 0.6,
            lifetime: 2.8,
            radius: 14.0,
            pierce: 3,
            faction: Faction::Boss,
            owner_boss_id: owner_id,
            source_weapon: Some(WeaponType::SoulPhantoms),
            homing_strength: 7.5,
        });
        presentation.spawn_particles(p_pos, 10, Tint::Magenta, 40.0);
    }
}

fn collect_structure_deaths_and_rewards(presentation: &mut dyn PresentationSink, world: &mut World, scratch: &mut CombatScratch) {
    let CombatScratch { dropped_gems, destroyed_events, .. } = scratch;
    let obelisk_reset_hp = crate::content::structures::OBELISK_BASE_HP_PER_BOSS * world.living_boss_count().max(1) as f32;
    world.structures.retain_live_or(|structures, slot| {
        let kind = structures.structure_type[slot];
        if kind == crate::content::structures::STRUCTURE_OBELISK {
            if structures.is_active[slot] {
                structures.is_active[slot] = false;
                let health = &mut structures.health[slot];
                health.max = obelisk_reset_hp;
                health.current = health.max;
                structures.state_timer[slot] = 0.0;
                destroyed_events.push((structures.id[slot], structures.pos[slot], kind));
            }
            // A dormant obelisk stays in the table.
            true
        } else {
            destroyed_events.push((structures.id[slot], structures.pos[slot], kind));
            false
        }
    });

    for (st_id, st_pos, st_type) in destroyed_events.drain(..) {
        match st_type {
            altar_type if crate::content::structures::is_altar_structure_type(altar_type) => {
                let altar_tier = crate::content::structures::altar_tier_from_structure_type(altar_type).unwrap_or(1);
                world.boss_altars_destroyed_total += 1;
                presentation.shake_screen(14.0);
                if presentation.enabled() {
                    presentation.spawn_particles(st_pos, 50, Tint::Purple, 190.0);
                    presentation.spawn_particles(st_pos, 35, Tint::Red, 150.0);
                    presentation.push_audio(AudioEvent::AltarBreak);
                    presentation.spawn_particles(st_pos, 25, Tint::Gold, 130.0);
                    presentation.add_floating_text(st_pos, format_args!("АЛТАРЬ ТИРА {} УНИЧТОЖЕН!", altar_tier), Tint::Gold, 1.6);
                }

                let total_altar_xp = 150.0 + altar_tier.saturating_sub(1) as f32 * 40.0;
                world.structure_contributors.remove(&st_id);
                world.grant_shared_boss_xp(total_altar_xp);
                if presentation.enabled() {
                    presentation.add_floating_text(
                        st_pos,
                        format_args!("АЛТАРЬ ТИРА {} УНИЧТОЖЕН! +{:.0} XP ВСЕМ!", altar_tier, total_altar_xp),
                        Tint::Gold,
                        1.8,
                    );
                }

                // Дропаем утилитный магнит без дублирования опыта
                dropped_gems.push(SoulGemEntity {
                    id: st_id * 3,
                    pos: st_pos,
                    xp_value: 0.0,
                    is_magnet: true,
                });
            }
            crate::content::structures::STRUCTURE_WALL => {
                presentation.shake_screen(6.0);
                presentation.spawn_particles(st_pos, 16, Tint::DarkGray, 90.0);
                presentation.spawn_particles(st_pos, 8, Tint::Orange, 70.0);
                presentation.add_floating_text(st_pos, format_args!("БАРЬЕР СЛОМАН!"), Tint::LightGray, 1.1);
                dropped_gems.push(SoulGemEntity {
                    id: st_id * 3,
                    pos: st_pos,
                    xp_value: 15.0,
                    is_magnet: false,
                });
            }
            crate::content::structures::STRUCTURE_OBELISK => {
                world.boss_obelisks_deactivated_total += 1;
                presentation.push_audio(AudioEvent::RiftClose);

                world.structure_contributors.remove(&st_id);
                world.obelisk_contributors.remove(&st_id);

                for actor in 0..world.bosses.len() {
                    let player = world.bosses.row_mut(actor);
                    let pos = *player.boss_pos;
                    if player.boss_health.is_alive() {
                        player.boss_health.heal(player.boss_health.max * 0.15);
                    }
                    if *player.human_controlled {
                        *player.pending_relic_choices += 1;
                        presentation.add_floating_text(
                            pos,
                            format_args!("⚡ РАЗЛОМ ЗАКРЫТ! ВЫБЕРИТЕ РЕЛИКВИЮ!"),
                            Tint::Gold,
                            3.0,
                        );
                    } else {
                        let granted_relic = grant_boss_relic_reward(presentation, world, actor);
                        if presentation.enabled() {
                            let relic_name = granted_relic
                                .map(|r| crate::content::passives::get_passive_def(r).name)
                                .unwrap_or("Усиление Характеристик");
                            presentation.add_floating_text(
                                pos,
                                format_args!("⚡ ДАР РАЗЛОМА: [{}]!", relic_name),
                                Tint::Gold,
                                3.0,
                            );
                        }
                    }
                }
                presentation.shake_screen(25.0);
                presentation.spawn_particles(st_pos, 80, Tint::Gold, 260.0);
                presentation.spawn_particles(st_pos, 60, Tint::Purple, 220.0);
                presentation.spawn_particles(st_pos, 40, Tint::SkyBlue, 180.0);
                presentation.add_floating_text(
                    st_pos,
                    format_args!("ИНФЕРНАЛЬНЫЙ РАЗЛОМ ЗАКРЫТ! ВЫБЕРИТЕ РЕЛИКВИЮ!"),
                    Tint::Gold,
                    3.2,
                );
                // Дропаем утилитный магнит без повторного начисления XP (xp_value: 0.0)
                dropped_gems.push(SoulGemEntity {
                    id: st_id * 3,
                    pos: st_pos,
                    xp_value: 0.0,
                    is_magnet: true,
                });
            }
            _ => {}
        }
    }
}

fn apply_corpse_explosions(presentation: &mut dyn PresentationSink, world: &mut World, scratch: &mut CombatScratch) {
    let CombatScratch { nearby, corpse_explosions, .. } = scratch;
    if !corpse_explosions.is_empty() { presentation.push_audio(AudioEvent::Ember); }
    for (pos, dmg, radius, owner_boss_id) in corpse_explosions.drain(..) {
        presentation.spawn_particles(pos, 18, Tint::Orange, 140.0);
        world.spatial_grid.query_nearby_into(pos, radius, nearby);
        let radius_sq = radius * radius;
        for &idx in nearby.iter() {
            if world.mobs.visible().positions().get(idx)
                .is_some_and(|candidate| candidate.distance_squared(pos) < radius_sq)
            {
                let mob = world.mobs.row_mut(idx);
                mob.health.take_attributed_damage(dmg, mob.last_hit_boss_id, owner_boss_id);
            }
        }
    }
}

fn distribute_gem_xp_and_level_ups(presentation: &mut dyn PresentationSink, world: &mut World, scratch: &mut CombatScratch) {
    // All grid queries are finished. Reuse the emptyable index buffer
    // here as raw gem IDs, not mob slots. It is cleared before exit.
    world.append_dropped_gems(&mut scratch.dropped_gems, &mut scratch.nearby);

    if world.gems.len() > 350 {
        merge_excess_gems(&mut world.gems, 300, world.bosses.boss_pos[0], &mut scratch.gem_cell_keys);
    }

    // 5. Подбор кристаллов душ всеми живыми Боссами за один проход
    let pickup_radius_sq = (BOSS_BODY_RADIUS + 20.0).powi(2);
    let mut collected_xp = 0.0;
    let mut magnet_picked = false;
    let presentation_enabled = presentation.enabled();
    let profiles = &scratch.profiles;
    let big_xp_picks = &mut scratch.big_xp_picks;
    let mut magnet_pick_pos: Option<Vec2> = None;

    world.gems.retain_by(|gems, slot| {
        let pos = gems.pos[slot];
        let mut picker_pos: Option<Vec2> = None;
        for profile in profiles {
            if pos.distance_squared(profile.pos) < pickup_radius_sq {
                picker_pos = Some(profile.pos);
                break;
            }
        }
        if let Some(p_pos) = picker_pos {
            if gems.is_magnet[slot] {
                magnet_picked = true;
                magnet_pick_pos.get_or_insert(p_pos);
            }
            let xp = gems.xp_value[slot];
            if presentation_enabled && xp >= 120.0 {
                big_xp_picks.push((p_pos, xp));
            }
            collected_xp += xp;
            false
        } else {
            true
        }
    });

    for (p_pos, xp) in big_xp_picks.drain(..) {
        presentation.add_floating_text(p_pos, format_args!("+{:.0} XP!", xp), Tint::Gold, 1.3);
    }

    if magnet_picked {
        if let Some(m_pos) = magnet_pick_pos {
            presentation.add_floating_text(m_pos, format_args!("МАГНИТ АКТИВИРОВАН!"), Tint::SkyBlue, 1.5);
        }
        for &xp in world.gems.xp_value.iter() {
            collected_xp += xp;
        }
        world.gems.clear();
    }

    if collected_xp > 0.0 {
        world.grant_shared_boss_xp(collected_xp);
    }
    crate::ecs::systems::coop::apply_all_pending_level_ups_with_presentation(presentation, world);
}

fn apply_phylactery_revives(presentation: &mut dyn PresentationSink, world: &mut World, scratch: &mut CombatScratch) {
    let CombatScratch { phylactery_bursts, .. } = scratch;
    for player in world.bosses.iter_mut() {
        if !player.boss_health.is_alive()
            && player.boss_inventory.has_passive(PassiveType::RevivalPhylactery)
            && !player.boss_inventory.has_used_phylactery_revive
        {
            player.boss_inventory.has_used_phylactery_revive = true;
            player.boss_health.current = player.boss_health.max;
            *player.boss_invulnerable_timer = 3.0;
            phylactery_bursts.push((*player.id, *player.boss_pos));
        }
    }
    for (boss_id, rev_pos) in phylactery_bursts.drain(..) {
        presentation.add_floating_text(
            rev_pos,
            format_args!("ВОСКРЕШЕНИЕ: ФИЛАКТЕРИЯ ВОЗРОЖДЕНИЯ!"),
            Tint::Gold,
            1.8,
        );
        presentation.push_audio(AudioEvent::Phylactery);
        presentation.shake_screen(18.0);
        presentation.spawn_particles(rev_pos, 60, Tint::Gold, 260.0);
        presentation.spawn_particles(rev_pos, 40, Tint::White, 320.0);
        apply_radial_mob_burst(world, rev_pos, 320.0, 160.0, 480.0, Some(boss_id));
    }
}

/// Один проход слияния кристаллов душ в ячейках `cell x cell` с сохранением нулевого и первого моментов:
/// M0 = sum(xp_i), центр масс = sum(xp_i * pos_i) / M0.
fn compress_gems_grid(gems: &mut crate::ecs::gems::GemTable, cell: f32, boss_pos: Vec2, keys: &mut Vec<(u64, usize)>) {
    let boss_dist_min_sq = 150.0 * 150.0;
    let inv_cell = 1.0 / cell.max(1.0);
    keys.clear();
    keys.reserve(gems.len());

    for (i, &is_magnet) in gems.is_magnet.iter().enumerate() {
        if is_magnet || gems.xp_value[i] <= 0.0 {
            continue;
        }
        let pos = gems.pos[i];
        if pos.distance_squared(boss_pos) < boss_dist_min_sq {
            continue;
        }
        let cx = (pos.x.max(0.0) * inv_cell).floor() as u32;
        let cy = (pos.y.max(0.0) * inv_cell).floor() as u32;
        keys.push((((cx as u64) << 32) | (cy as u64), i));
    }

    keys.sort_unstable_by_key(|&(k, _)| k);

    let mut idx = 0;
    while idx < keys.len() {
        let (cell_key, rep) = keys[idx];
        let mut m0 = gems.xp_value[rep];
        let mut m1 = gems.pos[rep] * m0;
        idx += 1;

        while idx < keys.len() && keys[idx].0 == cell_key {
            let i = keys[idx].1;
            let xp = gems.xp_value[i];
            m0 += xp;
            m1 += gems.pos[i] * xp;
            gems.xp_value[i] = 0.0;
            idx += 1;
        }

        if m0 > 0.0 {
            gems.pos[rep] = m1 / m0;
            gems.xp_value[rep] = m0;
        }
    }

    gems.retain_by(|table, slot| table.is_magnet[slot] || table.xp_value[slot] > 0.0);
}

/// Слияние избыточных кристаллов душ (Gem Merging):
/// Предотвращает просадки FPS от тысяч объектов на карте при сохранении 100% полученного опыта и центра масс!
fn merge_excess_gems(gems: &mut crate::ecs::gems::GemTable, target_max: usize, boss_pos: Vec2, keys: &mut Vec<(u64, usize)>) {
    if gems.len() <= target_max {
        return;
    }
    #[cfg(feature = "allocation-profile")]
    let _timing = scope(Section::GemMerge);
    compress_gems_grid(gems, 70.0, boss_pos, keys);
    if gems.len() > target_max {
        compress_gems_grid(gems, 140.0, boss_pos, keys);
    }
}

fn grant_boss_relic_reward(presentation: &mut dyn PresentationSink, world: &mut World, actor: usize) -> Option<PassiveType> {
    use crate::ecs::components::inventory::PerkChoice;

    let player = world.bosses.row_mut(actor);
    let options = crate::ecs::systems::boss_ai::generate_relic_choices(&player.boss_inventory);
    if let Some(choice) = options.into_iter().next() {
        let granted = match choice {
            PerkChoice::UpgradePassive(kind) => Some(kind),
            _ => None,
        };
        crate::ecs::systems::boss_ai::apply_perk_choice_with_presentation(presentation, world, actor, choice);
        granted
    } else {
        // Все слоты заполнены и прокачаны до 5-го уровня: альтернативное усиление характеристик
        player.boss_health.max += 250.0;
        player.boss_health.heal(250.0);
        player.boss_resistances.flat_armor += 3.0;
        None
    }
}

#[cfg(test)]
#[path = "combat/gem_merge_tests.rs"]
mod gem_merge_tests;

#[cfg(test)]
mod tests {
    use glam::vec2;
    use super::*;
    use crate::core::spatial_grid::{SpatialGrid, SpatialGridBackend};
    use crate::ecs::components::inventory::{PassiveSlot, WeaponSlot};
    use crate::ecs::world::{MobEntity, ProjectileEntity};

    #[test]
    fn titan_and_single_gem_drops_have_distinct_ids() {
        let mut world = World::seeded(7, true);
        for (id, tier) in [(2, 8), (20, 1)] {
            let mut mob = MobEntity::new_test(id, Vec2::ZERO, tier);
            mob.health.current = 0.0;
            world.mobs.push(mob);
        }
        let mut scratch = CombatScratch::default();
        collect_mob_deaths_and_drops(&mut NoPresentation, &mut world, &mut scratch);
        let mut ids: Vec<_> = scratch.dropped_gems.iter().map(|gem| gem.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(scratch.dropped_gems.len(), 4);
        assert_eq!(ids.len(), 4);
    }

    #[test]
    fn drops_follow_defeated_slots_not_ids_after_stable_compaction() {
        use crate::core::random::Pcg32;
        let mut world = World::seeded(87, true);
        let center = vec2(1000.0, 1000.0);
        for (slot, (id, tier, dead, elite)) in [
            (92, 1, false, false),
            (84, 8, true, true),
            (13, 3, true, false),
            (71, 1, false, false),
            (11, 1, true, false),
            (110, 1, false, false),
        ].into_iter().enumerate() {
            let mut mob = MobEntity::new_test(id, center + Vec2::Y * (20.0 * slot as f32), tier);
            if dead {
                mob.health.current = 0.0;
            }
            mob.is_elite = elite;
            world.mobs.push(mob);
        }
        struct Defeated(Vec<usize>);
        impl PresentationSink for Defeated {
            fn enabled(&self) -> bool { true }
            fn mob_defeated(&mut self, _: Vec2, _: f32, id: usize) { self.0.push(id); }
            fn emit(&mut self, _: PresentationEvent<'_>) {}
        }
        let before = world.mobs.visible().positions().to_vec();
        let mut sink = Defeated(Vec::new());
        let mut scratch = CombatScratch::default();
        world.run_authoritative(|w| collect_mob_deaths_and_drops(&mut sink, w, &mut scratch));
        assert_eq!(sink.0, [84, 13, 11]);
        assert_eq!(world.mobs.visible().ids(), &[92, 71, 110]);
        assert_eq!(world.mobs.visible().positions(), &[before[0], before[3], before[5]]);
        let mut rng = Pcg32::new(87);
        let elite_magnet = rng.next_f64() < 0.08;
        let normal_magnet = rng.next_f64() < 0.015;
        let last_magnet = rng.next_f64() < 0.015;
        let rewards: Vec<_> = scratch.dropped_gems.iter().map(|g| (g.id, g.is_magnet)).collect();
        assert_eq!(rewards, [(252, elite_magnet), (253, false), (254, false), (39, normal_magnet), (33, last_magnet)]);
        assert_eq!(world.simulation_rng_preview(), rng.next_u32());
    }

    #[test]
    fn radial_burst_matches_the_dense_path_at_exact_edges_and_with_dead_targets() {
        let mut results = Vec::new();
        for indexed in [false, true] {
            let mut world = World::seeded(73, true);
            let origin = vec2(1000.0, 1000.0);
            for (id, offset, hp) in [
                (9, 0.0, 100.0), (7, 15.0, 100.0), (5, 18.0, 0.0), (2, 20.0, 100.0), (8, 21.0, 100.0),
            ] {
                let mut m = MobEntity::new_test(id, origin + Vec2::X * offset, 1);
                m.health.current = hp;
                if hp == 0.0 { m.last_hit_boss_id = Some(2); }
                world.mobs.push(m);
            }
            if indexed { world.rebuild_spatial_grid(); }
            let rng = world.simulation_rng_preview();
            apply_radial_mob_burst(&mut world, origin, 20.0, 30.0, 30.0, Some(7));
            assert_eq!(world.simulation_rng_preview(), rng);
            results.push(world.mobs.iter().map(|row| (row.id, row.health.current, row.vel, row.last_hit_boss_id)).collect::<Vec<_>>());
        }
        assert_eq!(results[0], results[1]);
        assert_eq!(results[0], [
            (9, 70.0, Vec2::ZERO, Some(7)),
            (7, 70.0, Vec2::X * 30.0, Some(7)),
            (5, 0.0, Vec2::ZERO, Some(2)),
            (2, 100.0, Vec2::ZERO, None),
            (8, 100.0, Vec2::ZERO, None),
        ]);
    }

    fn sorted_contact_prefix(contacts: &mut Vec<ProjectileContact>, limit: usize) {
        contacts.sort_unstable_by(ProjectileContact::compare);
        contacts.truncate(limit);
    }

    #[test]
    fn contact_selection_matches_sort_at_every_pierce_cutoff() {
        let contacts = [
            ProjectileContact { distance: 20.0, id: 1, target: ProjectileTarget::Mob(0) },
            ProjectileContact { distance: 10.0, id: 4, target: ProjectileTarget::Structure(0) },
            ProjectileContact { distance: 0.0, id: 9, target: ProjectileTarget::Structure(1) },
            ProjectileContact { distance: 10.0, id: 4, target: ProjectileTarget::Mob(1) },
            ProjectileContact { distance: 10.0, id: 3, target: ProjectileTarget::Mob(2) },
        ];
        for offset in 0..contacts.len() {
            let mut input = contacts.clone();
            input.rotate_left(offset);
            for limit in 0..=input.len() + 1 {
                let mut expected = input.to_vec();
                sorted_contact_prefix(&mut expected, limit);
                let mut actual = input.to_vec();
                keep_first_projectile_contacts(&mut actual, limit);
                assert_eq!(actual, expected, "offset={offset} pierce={limit}");
            }
        }
        let mut expected = contacts.to_vec();
        sorted_contact_prefix(&mut expected, 4);
        assert_eq!(
            expected.into_iter().map(|contact| contact.target).collect::<Vec<_>>(),
            [ProjectileTarget::Structure(1), ProjectileTarget::Mob(2), ProjectileTarget::Mob(1), ProjectileTarget::Structure(0)],
        );
    }

    #[test]
    #[ignore = "run in release mode for comparable contact-ordering timings"]
    fn projectile_contact_selection_benchmark() {
        use std::{hint::black_box, time::Instant};

        fn partial_at_limit(contacts: &mut Vec<ProjectileContact>, limit: usize) {
            if contacts.len() > limit {
                contacts.select_nth_unstable_by(limit, ProjectileContact::compare);
                contacts.truncate(limit);
            }
            contacts.sort_unstable_by(ProjectileContact::compare);
        }

        fn bounded_insert(contacts: &mut Vec<ProjectileContact>, limit: usize) {
            let kept = limit.min(contacts.len());
            contacts[..kept].sort_unstable_by(ProjectileContact::compare);
            for index in kept..contacts.len() {
                if contacts[index].compare(&contacts[kept - 1]).is_lt() {
                    let position = contacts[..kept].partition_point(|contact| contact.compare(&contacts[index]).is_lt());
                    contacts.swap(index, kept - 1);
                    contacts[position..kept].rotate_right(1);
                }
            }
            contacts.truncate(kept);
        }

        type Selection = fn(&mut Vec<ProjectileContact>, usize);
        let strategies: [Selection; 4] = [
            sorted_contact_prefix, partial_at_limit, keep_first_projectile_contacts, bounded_insert,
        ];
        println!("layout   hits    k       sort   previous      pivot    bounded (median ns, input copy included)");
        let mut rng = fastrand::Rng::with_seed(717);
        for grouped in [false, true] {
            for hits in [4, 16, 64, 256, 1024] {
                let inputs: Vec<Vec<_>> = (0..32).map(|_| {
                    let mut input: Vec<_> = (0..hits).map(|index| ProjectileContact {
                        distance: rng.usize(..hits) as f64 * 0.25,
                        id: index,
                        target: if index % 11 == 0 {
                            ProjectileTarget::Structure(index)
                        } else {
                            ProjectileTarget::Mob(index)
                        },
                    }).collect();
                    if grouped {
                        input.sort_unstable_by(|a, b| b.distance.total_cmp(&a.distance));
                        for group in input.chunks_mut(8) {
                            rng.shuffle(group);
                        }
                    }
                    input
                }).collect();
                let mut work = Vec::with_capacity(hits);
                for limit in [1, 3, 25, 99] {
                    for input in &inputs {
                        let mut expected = input.clone();
                        sorted_contact_prefix(&mut expected, limit);
                        for strategy in strategies {
                            work.clone_from(input);
                            strategy(&mut work, limit);
                            assert_eq!(work, expected);
                        }
                    }
                    let mut nanos = [[0; 7]; 4];
                    let iterations = 32_768 / hits.max(8);
                    for pass in 0..8 {
                        for offset in 0..strategies.len() {
                            let index = (pass + offset) % strategies.len();
                            let start = Instant::now();
                            for input in inputs.iter().cycle().take(iterations) {
                                work.clone_from(black_box(input));
                                strategies[index](&mut work, limit);
                                black_box(&work);
                            }
                            if pass > 0 {
                                nanos[index][pass - 1] = start.elapsed().as_nanos() / iterations as u128;
                            }
                        }
                    }
                    let [sort_ns, previous_ns, pivot_ns, bounded_ns] = nanos.map(|mut samples| {
                        samples.sort_unstable();
                        samples[3]
                    });
                    let layout = if grouped { "grouped" } else { "mixed" };
                    println!("{layout:7} {hits:5} {limit:4} {sort_ns:10} {previous_ns:10} {pivot_ns:10} {bounded_ns:10}");
                }
            }
        }
    }

    fn swept_projectile(faction: Faction, pierce: u8) -> ProjectileEntity {
        ProjectileEntity {
            id: 800,
            pos: vec2(1140.0, 1000.0),
            prev_pos: vec2(960.0, 1000.0),
            vel: vec2(3600.0, 0.0),
            damage: 25.0,
            damage_type: DamageType::True,
            armor_penetration: 0.0,
            lifetime: 0.05,
            radius: 1.0,
            pierce,
            faction,
            owner_boss_id: (faction == Faction::Boss).then_some(1),
            source_weapon: None,
            homing_strength: 0.0,
        }
    }

    #[test]
    fn incoming_numbers_only_report_applied_hp_after_barrier_cap_and_overkill() {
        #[derive(Default)]
        struct Notices(Vec<(bool, f32)>);
        impl PresentationSink for Notices {
            fn enabled(&self) -> bool { true }
            fn emit(&mut self, event: PresentationEvent<'_>) {
                if let PresentationEvent::Damage { amount, kind, .. } = event {
                    match kind {
                        DamageNotice::BossProjectile => self.0.push((false, amount)),
                        DamageNotice::BossExplosion => self.0.push((true, amount)),
                        _ => {}
                    }
                }
            }
        }
        for explosion in [false, true] {
            for shroud in [false, true] {
                let mut world = World::seeded(16, false);
                let pos = vec2(1010., 1000.);
                world.bosses.boss_pos[0] = pos;
                world.bosses.boss_inventory[0].astral_cloak_charges = 1;
                if shroud {
                    world.bosses.boss_inventory[0].weapons.push(WeaponSlot {
                        kind: WeaponType::BloodEmperorShroud, level: 1, cooldown_timer: 99.,
                        base_cooldown: 1., damage: 1., is_evolved: true,
                        limit_break_level: 0, bonus_projectiles: 0,
                    });
                }
                let strike = |world: &mut World, notices: &mut Notices| {
                    if explosion {
                        // A killed test mob also awards XP and can level up
                        // the player (+30 HP). Isolate the real blast resolver.
                        let mut scratch = CombatScratch::default();
                        collect_live_boss_profiles(world, &mut scratch.profiles);
                        scratch.kamikaze_explosions.push((pos, 220., 95.));
                        resolve_kamikaze_explosions(notices, world, &mut scratch);
                        return;
                    } else {
                        world.projectiles.push(swept_projectile(Faction::Director, 1));
                    }
                    update_combat_with_presentation(notices, world, 0.05);
                };
                let mut notices = Notices::default();
                let start = world.bosses.boss_health[0].current;
                let tally = world.total_damage_dealt_to_boss;
                strike(&mut world, &mut notices);
                assert_eq!(world.bosses.boss_inventory[0].astral_cloak_charges, 0);
                assert_eq!(world.bosses.boss_health[0].current, start);
                assert!(notices.0.is_empty());
                strike(&mut world, &mut notices);
                let removed = start - world.bosses.boss_health[0].current;
                assert!(removed > 0.);
                if shroud { assert_eq!(removed, 12.); }
                assert_eq!(notices.0, [(explosion, removed)]);
                world.bosses.boss_health[0].current = 3.;
                strike(&mut world, &mut notices);
                assert_eq!(notices.0, [(explosion, removed), (explosion, 3.)]);
                assert_eq!(world.total_damage_dealt_to_boss, tally + removed + 3.);
            }
        }
    }

    fn occult_prism_world() -> World {
        let mut world = World::seeded(16, true);
        world.bosses.boss_pos[0] = vec2(850.0, 1000.0);
        world.bosses.boss_health[0].current = 500.0;
        world.bosses.boss_inventory[0].passives.push(PassiveSlot {
            kind: PassiveType::OccultPrism,
            level: 1,
        });
        world
    }

    #[test]
    fn sweep_distinguishes_overlap_tangency_and_endpoint_only_contact() {
        let start = vec2(0.0, 0.0);
        let end = vec2(10.0, 0.0);
        let sweep = ProjectileSweep::new(start, end);
        assert_eq!(sweep.first_circle_contact(vec2(5.0, 0.0), 2.0), Some(3.0));
        assert_eq!(sweep.first_circle_contact(vec2(5.0, 2.0), 2.0), None);
        assert_eq!(sweep.first_circle_contact(vec2(12.0, 0.0), 2.0), None);
        let stopped = ProjectileSweep::new(start, start);
        assert_eq!(stopped.first_circle_contact(vec2(1.0, 0.0), 2.0), Some(0.0));
        assert_eq!(stopped.first_circle_contact(vec2(2.0, 0.0), 2.0), None);
    }

    #[test]
    fn final_projectile_tick_checks_only_travel_before_expiry_and_current_target_position() {
        use crate::ecs::systems::movement::update_movement;
        for (end_position, hit) in [(vec2(992.0, 1000.0), true), (vec2(1020.0, 1000.0), false),
            (vec2(992.0, 1040.0), false)] {
            let mut world = World::seeded(53, true);
            let mut shot = swept_projectile(Faction::Boss, 1);
            shot.pos = shot.prev_pos;
            shot.vel = vec2(2000.0, 0.0);
            shot.lifetime = 0.02;
            world.projectiles.push(shot);
            update_movement(&mut world, 0.05);
            assert_eq!(world.projectiles.pos[0].x, 1000.0);
            // Combat samples the target after movement. A target crossing the line
            // and leaving it inside this tick has the same contract as this end point.
            let mut mob = MobEntity::new_test(10, end_position, 1);
            mob.radius = 5.0;
            let initial = mob.health.current;
            world.mobs.push(mob);
            world.rebuild_spatial_grid();
            update_combat(&mut world, 0.05);
            assert_eq!(world.mobs.row(0).health.current, initial - if hit { 25.0 } else { 0.0 });
            assert!(world.projectiles.is_empty());
        }
    }

    #[test]
    fn mortar_skips_boundary_and_does_not_recredit_a_dead_target() {
        let mut world = World::seeded(15, true);
        let center = vec2(1000.0, 1000.0);
        for (id, offset) in [(10, 0.0), (11, 55.0)] {
            let mut mob = MobEntity::new_test(id, center + vec2(offset, 0.0), 1);
            mob.health.current = 10.0;
            world.mobs.push(mob);
        }
        world.rebuild_spatial_grid();
        let mut scratch = CombatScratch::default();
        scratch.mortar_explosions.extend([(center, 55.0, 20.0, Some(1)), (center, 55.0, 20.0, Some(2))]);
        apply_mortar_explosions(&mut NoPresentation, &mut world, &mut scratch);
        assert_eq!(world.mobs.row(0).health.current, 0.0);
        assert_eq!(world.mobs.row(0).last_hit_boss_id, Some(1));
        assert_eq!(world.mobs.row(1).health.current, 10.0);
    }

    #[test]
    fn occult_prism_heals_the_owner_for_each_direct_mob_contact() {
        let mut world = occult_prism_world();
        assert!(world.add_coop_boss(7, vec2(850.0, 1200.0), "owner", 0));
        let owner = world.boss_by_id_mut(7).unwrap();
        owner.boss_health.current = 500.0;
        owner.boss_inventory.passives.push(PassiveSlot { kind: PassiveType::OccultPrism, level: 1 });

        let mut armored = MobEntity::new_test(10, vec2(1000.0, 1000.0), 1);
        armored.resistances.flat_armor = 50.0;
        armored.resistances.physical_res = 0.2;
        let mut resistant = MobEntity::new_test(11, vec2(1060.0, 1000.0), 1);
        resistant.resistances.physical_res = 0.5;
        world.mobs.extend([armored, resistant]);

        let mut projectile = swept_projectile(Faction::Boss, 2);
        projectile.owner_boss_id = Some(7);
        projectile.damage = 100.0;
        projectile.damage_type = DamageType::Physical;
        world.projectiles.push(projectile);

        update_combat(&mut world, 0.05);

        assert!((world.mobs.row(0).health.current - 80.0).abs() < 1e-4);
        assert!((world.mobs.row(1).health.current - 50.0).abs() < 1e-4);
        assert_eq!(world.bosses.boss_health[0].current, 500.0);
        assert!((world.boss_by_id(7).unwrap().boss_health.current - 504.2).abs() < 1e-4);
        assert!(world.projectiles.is_empty());
    }

    #[test]
    fn occult_prism_and_other_projectile_lifesteal_use_remaining_mob_hp() {
        for (damage_type, source_weapon, extra_heal, extra_passive) in [
            (DamageType::True, Some(WeaponType::ArcaneScepter), 0.0, None),
            (DamageType::Physical, Some(WeaponType::BloodHarvest), 2.0, None),
            (DamageType::Fire, None, 0.8, Some(PassiveType::Pyromaniac)),
        ] {
            let mut world = occult_prism_world();
            if let Some(kind) = extra_passive {
                world.bosses.boss_inventory[0].passives.push(PassiveSlot { kind, level: 1 });
            }
            let mut mob = MobEntity::new_test(10, vec2(1000.0, 1000.0), 1);
            mob.health.current = 10.0;
            world.mobs.push(mob);

            let mut projectile = swept_projectile(Faction::Boss, 1);
            projectile.damage = 100.0;
            projectile.damage_type = damage_type;
            projectile.source_weapon = source_weapon;
            world.projectiles.push(projectile.clone());
            projectile.id += 1;
            world.projectiles.push(projectile);

            update_combat(&mut world, 0.05);

            assert!(world.mobs.is_empty());
            let expected_hp = 500.6 + extra_heal;
            let actual_hp = world.bosses.boss_health[0].current;
            assert!(
                (actual_hp - expected_hp).abs() < 1e-4,
                "{damage_type:?}: expected owner HP {expected_hp}, got {actual_hp}"
            );
        }
    }

    #[test]
    fn occult_prism_ignores_unowned_projectiles_and_structure_hits() {
        let mut world = occult_prism_world();
        crate::content::structures::spawn_wall(&mut world, vec2(1020.0, 1000.0));
        world.structures.pos[0] = vec2(1020.0, 1000.0);
        world.structures.radius[0] = 10.0;
        let wall_hp = world.structures.health[0].current;
        world.mobs.push(MobEntity::new_test(20, vec2(1070.0, 1000.0), 1));

        let shot = swept_projectile(Faction::Boss, 1);
        let mut unowned = swept_projectile(Faction::Boss, 1);
        unowned.id += 1;
        unowned.prev_pos.x = 1040.0;
        unowned.owner_boss_id = None;
        world.projectiles.extend([shot, unowned]);

        update_combat(&mut world, 0.05);

        assert_eq!(world.structures.health[0].current, wall_hp - 25.0);
        assert_eq!(world.mobs.row(0).health.current, 75.0);
        assert_eq!(world.bosses.boss_health[0].current, 500.0);
    }

    #[test]
    fn occult_prism_does_not_heal_from_the_damage_queue() {
        let mut world = occult_prism_world();
        world.mobs.push(MobEntity::new_test(10, vec2(1000.0, 1000.0), 1));
        world.damage_queue.push(
            DamagePacket::mob(Some(0), 0, 10, 40.0, DamageType::Ice, 0.0).with_owner(Some(1)),
        );

        update_combat(&mut world, 0.05);

        assert!(world.damage_queue.is_empty());
        assert_eq!(world.mobs.row(0).health.current, 60.0);
        assert_eq!(world.mobs.row(0).last_hit_boss_id, Some(1));
        assert_eq!(world.bosses.boss_health[0].current, 500.0);
    }

    #[test]
    fn occult_prism_does_not_heal_from_death_ray() {
        let mut world = occult_prism_world();
        world.bosses.boss_inventory[0].weapons = vec![WeaponSlot {
            kind: WeaponType::DeathRay,
            level: 1,
            cooldown_timer: 0.0,
            base_cooldown: 1.0,
            damage: 40.0,
            is_evolved: true,
            limit_break_level: 0,
            bonus_projectiles: 0,
        }];
        world.mobs.push(MobEntity::new_test(10, vec2(1000.0, 1000.0), 1));
        world.rebuild_spatial_grid();

        crate::ecs::systems::skills::update_skills(&mut world, 0, 0.05);
        assert!(world.bosses.death_ray_active[0].is_some());
        assert_eq!(world.damage_queue.len(), 1);
        assert!(world.projectiles.is_empty());
        update_combat(&mut world, 0.05);

        assert_eq!(world.mobs.row(0).health.current, 60.0);
        assert_eq!(world.mobs.row(0).last_hit_boss_id, Some(1));
        assert_eq!(world.bosses.boss_health[0].current, 500.0);
    }

    #[test]
    fn occult_prism_heals_from_direct_fire_and_poison_hits_but_not_their_dot() {
        for (damage_type, dps_ratio) in [(DamageType::Fire, 0.3), (DamageType::Poison, 0.4)] {
            let mut world = occult_prism_world();
            let mut mob = MobEntity::new_test(10, vec2(1000.0, 1000.0), 1);
            mob.speed = 0.0;
            world.mobs.push(mob);
            let mut projectile = swept_projectile(Faction::Boss, 1);
            projectile.damage_type = damage_type;
            projectile.damage = 40.0;
            world.projectiles.push(projectile);

            update_combat(&mut world, 0.05);
            assert_eq!(world.mobs.row(0).health.current, 60.0);
            let healed_hp = world.bosses.boss_health[0].current;
            assert!((healed_hp - 502.4).abs() < 1e-4, "{damage_type:?}");

            crate::ecs::systems::movement::update_movement(&mut world, 0.05);
            update_combat(&mut world, 0.05);

            assert!((world.mobs.row(0).health.current - (60.0 - 40.0 * dps_ratio * 0.05)).abs() < 1e-4);
            assert_eq!(world.bosses.boss_health[0].current, healed_hp);
        }
    }

    #[test]
    fn swept_contacts_use_time_then_id_in_both_dense_grids() {
        for backend in [SpatialGridBackend::DenseLinked, SpatialGridBackend::DenseCsr] {
            for order in [[2, 1, 3], [3, 1, 2]] {
                let mut world = World::new();
                world.is_headless = true;
                world.spatial_grid = SpatialGrid::new_with_backend(crate::core::MAP_WIDTH, crate::core::MAP_HEIGHT, backend);
                for id in order {
                    let x = if id == 3 { 1050.0 } else { 1000.0 };
                    let mut mob = MobEntity::new_test(id, vec2(x, 1000.0), 1);
                    mob.radius = 5.0;
                    world.mobs.push(mob);
                }
                world.projectiles.push(swept_projectile(Faction::Boss, 1));
                update_combat(&mut world, 0.05);
                for mob in world.mobs.iter() {
                    assert_eq!(mob.health.current, if mob.id == 1 { 75.0 } else { 100.0 });
                }
                assert!(world.projectiles.is_empty());
            }
        }
    }

    #[test]
    fn wall_consumes_first_contact_and_second_pierce_reaches_mob() {
        for pierce in [1, 2] {
            let mut world = World::new();
            world.is_headless = true;
            crate::content::structures::spawn_wall(&mut world, vec2(1000.0, 1000.0));
            world.structures.pos[0] = vec2(1020.0, 1000.0);
            world.structures.radius[0] = 10.0;
            let wall_hp = world.structures.health[0].current;
            world.mobs.push(MobEntity::new_test(2, vec2(1070.0, 1000.0), 1));
            world.projectiles.push(swept_projectile(Faction::Boss, pierce));

            update_combat(&mut world, 0.05);

            assert_eq!(world.structures.health[0].current, wall_hp - 25.0);
            assert_eq!(world.mobs.row(0).health.current, if pierce == 2 { 75.0 } else { 100.0 });
        }
    }

    #[test]
    fn large_mob_radius_is_included_in_swept_broad_phase() {
        let mut world = World::new();
        world.is_headless = true;
        let mut mob = MobEntity::new_test(9, vec2(1000.0, 1100.0), 18);
        mob.radius = 105.0;
        let initial = mob.health.current;
        world.mobs.push(mob);
        world.projectiles.push(swept_projectile(Faction::Boss, 1));

        update_combat(&mut world, 0.05);

        assert_eq!(world.mobs.row(0).health.current, initial - 25.0);
    }

    #[test]
    fn director_projectile_hits_nearest_player_before_primary() {
        let mut world = World::new();
        world.is_headless = true;
        world.bosses.boss_pos[0] = vec2(1100.0, 1000.0);
        world.add_coop_boss(2, vec2(1010.0, 1000.0), "coop", 0);
        world.bosses.boss_inventory[0].astral_cloak_charges = 0;
        world.bosses.boss_inventory[1].astral_cloak_charges = 0;
        let primary_hp = world.bosses.boss_health[0].current;
        let coop_hp = world.bosses.boss_health[1].current;
        world.projectiles.push(swept_projectile(Faction::Director, 1));

        update_combat(&mut world, 0.05);

        assert_eq!(world.bosses.boss_health[0].current, primary_hp);
        assert_eq!(world.bosses.boss_health[1].current, coop_hp - 25.0);
    }

    #[test]
    fn queued_overkill_does_not_transfer_soul_feast() {
        let mut world = World::new();
        world.is_headless = true;
        world.add_coop_boss(2, vec2(150.0, 100.0), "coop", 0);
        world.bosses.boss_health[1].current = 100.0;
        world.bosses.boss_inventory[1].weapons.push(crate::ecs::components::inventory::WeaponSlot {
            kind: WeaponType::SoulFeast,
            level: 1,
            cooldown_timer: 99.0,
            base_cooldown: 1.0,
            damage: 1.0,
            is_evolved: true,
            limit_break_level: 0,
            bonus_projectiles: 0,
        });
        world.mobs.push(MobEntity::new_test(10, vec2(1000.0, 1000.0), 1));
        for owner_id in [1, 2] {
            world.damage_queue.push(DamagePacket::mob(Some(0), 0, 10, 200.0, DamageType::True, 0.0).with_owner(Some(owner_id)));
        }

        update_combat(&mut world, 0.05);

        assert!(world.mobs.is_empty());
        assert_eq!(world.bosses.boss_health[1].current, 100.0);
    }

    #[test]
    fn lethal_chain_lightning_credits_the_projectile_owner() {
        let mut world = World::seeded(17, true);
        world.add_coop_boss(7, vec2(150.0, 100.0), "coop", 0);
        for player in world.bosses.iter_mut() {
            player.boss_health.current = 100.0;
            player.boss_inventory.weapons.push(crate::ecs::components::inventory::WeaponSlot {
                kind: WeaponType::SoulFeast,
                level: 1,
                cooldown_timer: 99.0,
                base_cooldown: 1.0,
                damage: 1.0,
                is_evolved: true,
                limit_break_level: 0,
                bonus_projectiles: 0,
            });
        }

        world.mobs.push(MobEntity::new_test(10, vec2(1000.0, 1000.0), 1));
        let mut jump_target = MobEntity::new_test(11, vec2(1070.0, 1000.0), 1);
        jump_target.health.current = 16.0;
        world.mobs.push(jump_target);
        world.damage_queue.push(
            DamagePacket::mob(Some(0), 1, 11, 2.0, DamageType::True, 0.0).with_owner(Some(1)),
        );
        let mut projectile = swept_projectile(Faction::Boss, 1);
        projectile.owner_boss_id = Some(7);
        projectile.source_weapon = Some(WeaponType::ChainLightning);
        world.projectiles.push(projectile);

        update_combat(&mut world, 0.05);

        assert_eq!(world.mobs.len(), 1);
        assert_eq!(world.mobs.row(0).id, 10);
        assert_eq!(world.mobs.row(0).health.current, 75.0);
        assert_eq!(world.boss_by_id(1).unwrap().boss_health.current, 100.0);
        assert_eq!(world.boss_by_id(7).unwrap().boss_health.current, 103.5);
        assert_eq!(world.gems.len(), 1);
        assert_eq!(world.gems.id[0], 33, "the first gem ID reserved for mob 11");
        assert_eq!(world.gems.xp_value[0], 4.5);
    }

    #[test]
    fn test_damage_queue_direct_index_fallback_and_capacity_retention() {
        let mut world = World::new();
        world.is_headless = true;
        world.damage_queue.reserve(128);
        let initial_cap = world.damage_queue.capacity();

        world.mobs.push(MobEntity::new_test(101, Vec2::new(100.0, 100.0), 1));
        world.mobs.push(MobEntity::new_test(102, Vec2::new(200.0, 200.0), 1));
        world.rebuild_spatial_grid();

        // Индекс 0 точный, индекс 99 устаревший (fallback по id = 102)
        world.damage_queue.push(DamagePacket::mob(Some(0), 0, 101, 25.0, DamageType::True, 1.0));
        world.damage_queue.push(DamagePacket::mob(Some(0), 99, 102, 40.0, DamageType::True, 1.0));
        // Индекс 0 указывает на 101, но id = 102 -> тоже fallback по id
        world.damage_queue.push(DamagePacket::mob(Some(0), 0, 102, 10.0, DamageType::True, 1.0));

        update_combat(&mut world, 0.05);

        assert!((world.mobs.row(0).health.current - 75.0).abs() < 1e-3);
        assert!((world.mobs.row(1).health.current - 50.0).abs() < 1e-3);
        assert!(world.damage_queue.is_empty());
        assert!(world.damage_queue.capacity() >= initial_cap);

        world.damage_queue.push(DamagePacket::mob(Some(0), 0, 101, 100.0, DamageType::True, 1.0));
        update_combat(&mut world, 0.05);
        assert_eq!(world.mobs.len(), 1);
        assert_eq!(world.mobs.row(0).id, 102);

        // The surviving mob moved into the removed mob's index. A stale reference to a
        // removed ID must not damage the new occupant, while the survivor's old index resolves by ID.
        world.damage_queue.push(DamagePacket::mob(Some(0), 0, 101, 15.0, DamageType::True, 1.0));
        world.damage_queue.push(DamagePacket::mob(Some(0), 1, 102, 5.0, DamageType::True, 1.0));
        update_combat(&mut world, 0.05);

        assert_eq!(world.mobs.row(0).health.current, 45.0);
        assert!(world.damage_queue.is_empty());
        assert!(world.damage_queue.capacity() >= initial_cap);
    }

    #[test]
    fn boss_damage_progress_accumulates_only_removed_hp_across_targets() {
        let mut world = World::seeded(41, true);
        assert!(world.add_coop_boss(2, vec2(2000.0, 2000.0), "ally", 0));
        for (player, health) in world.bosses.iter_mut().zip([5.0, 9.0]) {
            player.boss_health.current = health;
            player.boss_inventory.astral_cloak_charges = 0;
        }
        for id in [1, 1, 2] {
            world.damage_queue.push(DamagePacket::boss(Some(42), 100.0, DamageType::True, 0.0).with_owner(Some(id)));
        }
        update_combat(&mut world, 0.05);
        assert_eq!(world.total_damage_dealt_to_boss, 14.0);
        for (player, health) in world.bosses.iter().zip([5.0, 9.0]) {
            assert!(!player.boss_health.is_alive());
            assert_eq!(player.boss_inventory.damage_stats.melee_total, health);
            assert_eq!(player.boss_inventory.damage_stats.melee_hits_count, 1);
        }
    }

    #[test]
    fn queued_weapon_drain_uses_only_hp_remaining_after_earlier_hits() {
        for (weapon, ratio, on_kill_heal) in [
            (WeaponType::VampiricAura, 0.12, 0.0),
            (WeaponType::SoulFeast, 0.25 / 1.4, 3.5),
        ] {
            let mut world = World::seeded(49, true);
            let pos = world.bosses.boss_pos[0];
            world.bosses.boss_health[0].current = 100.0;
            world.bosses.boss_inventory[0].weapons = vec![WeaponSlot {
                kind: weapon,
                level: 1,
                cooldown_timer: 0.0,
                base_cooldown: 1.0,
                damage: 40.0,
                is_evolved: weapon == WeaponType::SoulFeast,
                limit_break_level: 0,
                bonus_projectiles: 0,
            }];
            world.mobs.push(MobEntity::new_test(11, pos + vec2(40.0, 0.0), 1));
            world.mobs.push(MobEntity::new_test(12, pos + vec2(0.0, 40.0), 1));
            for slot in 0..world.mobs.len() {
                let mob = world.mobs.row_mut(slot);
                mob.health.current = 4.0;
            }
            world.rebuild_spatial_grid();
            let id = world.mobs.row(0).id;
            world.damage_queue.push(DamagePacket::mob(None, 0, id, 5.0, DamageType::True, 0.0));
            crate::ecs::systems::skills::update_skills(&mut world, 0, 0.05);
            assert_eq!(world.scratch.damage_drains.len(), 1);
            assert_eq!(world.bosses.boss_health[0].current, 100.0);
            update_combat(&mut world, 0.05);
            assert!(world.mobs.is_empty());
            let hp = world.bosses.boss_health[0].current;
            assert!((hp - (100.0 + 4.0 * ratio + on_kill_heal)).abs() < 1e-4, "{weapon:?}: {hp}");
            assert!(world.scratch.damage_drains.is_empty());
        }
    }

    #[test]
    fn piercing_fire_hit_leaves_an_immune_mob_untouched_and_heals_for_the_next_target() {
        let mut world = occult_prism_world();
        let mut immune = MobEntity::new_test(10, vec2(1010.0, 1000.0), 1);
        immune.resistances.fire_res = 1.0;
        let vulnerable = MobEntity::new_test(11, vec2(1080.0, 1000.0), 1);
        world.mobs.extend([immune, vulnerable]);
        world.rebuild_spatial_grid();
        let mut shot = swept_projectile(Faction::Boss, 2);
        shot.owner_boss_id = Some(1);
        shot.damage = 50.0;
        shot.damage_type = DamageType::Fire;
        shot.armor_penetration = 1.0;
        world.projectiles.push(shot);

        update_combat(&mut world, 0.05);
        assert_eq!(world.mobs.row(0).health.current, 100.0);
        assert_eq!(world.mobs.row(0).last_hit_boss_id, None);
        assert_eq!(world.mobs.row(0).status.burn_timer, 0.0);
        assert_eq!(world.mobs.row(1).health.current, 50.0);
        assert_eq!(world.mobs.row(1).last_hit_boss_id, Some(1));
        assert_eq!(world.bosses.boss_health[0].current, 503.0);
    }
}

#[cfg(test)]
#[path = "combat/structure_death_contract.rs"]
mod structure_death_contract;
