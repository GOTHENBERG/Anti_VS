use crate::presentation::*;
use glam::Vec2;

#[cfg(feature = "allocation-profile")]
use crate::audit_timing::{Section, scope};
use crate::ecs::mobs::MobHealthGeometry;
use crate::ecs::world::{
    BossRoster, MAX_BOSSES, PRIMARY_BOSS_ID, PlayerId, World,
};
use crate::ecs::systems::boss_ai::handle_boss_level_up_with_presentation;

pub const REVIVE_RADIUS: f32 = 50.0;
pub const REVIVE_SECONDS: f32 = 6.0;
const REVIVE_HEALTH_FRACTION: f32 = 0.35;

/// Applies queued level-ups to one actor in the roster.
pub fn apply_pending_level_ups(world: &mut World, actor: usize) {
    apply_pending_level_ups_with_presentation(&mut NoPresentation, world, actor)
}

pub fn apply_pending_level_ups_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, actor: usize) {
    use crate::ecs::systems::boss_ai::{apply_perk_choice_with_presentation, generate_perk_choices, generate_relic_choices};

    let mut player = world.bosses.row_mut(actor);
    if *player.human_controlled {
        if player.level_up_options.is_some() {
            return;
        }
        if *player.pending_relic_choices > 0 {
            let options = generate_relic_choices(&player.boss_inventory);
            if options.is_empty() {
                *player.pending_relic_choices -= 1;
                player.boss_health.max += 250.0;
                player.boss_health.heal(250.0);
                player.boss_resistances.flat_armor += 3.0;
            } else {
                *player.perk_offer_id = player.perk_offer_id.wrapping_add(1);
                *player.level_up_options = Some(options);
            }
        } else if *player.pending_level_ups > 0 {
            let options = generate_perk_choices(&player.boss_inventory);
            if options.is_empty() {
                *player.pending_level_ups -= 1;
                if !apply_level_up_bonus(&mut player) {
                    player.boss_health.current = 0.0;
                }
            } else {
                *player.perk_offer_id = player.perk_offer_id.wrapping_add(1);
                *player.level_up_options = Some(options);
            }
        }
        return;
    }

    while world.bosses.pending_relic_choices[actor] > 0 {
        let player = world.bosses.row_mut(actor);
        *player.pending_relic_choices -= 1;
        let options = generate_relic_choices(&player.boss_inventory);
        if let Some(first) = options.first().cloned() {
            apply_perk_choice_with_presentation(presentation, world, actor, first);
        } else {
            player.boss_health.max += 250.0;
            player.boss_health.heal(250.0);
            player.boss_resistances.flat_armor += 3.0;
        }
    }

    while world.bosses.pending_level_ups[actor] > 0 {
        let mut player = world.bosses.row_mut(actor);
        *player.pending_level_ups -= 1;
        let was_alive = apply_level_up_bonus(&mut player);
        handle_boss_level_up_with_presentation(presentation, world, actor);
        if !was_alive {
            world.bosses.boss_health[actor].current = 0.0;
        }
    }
}

fn apply_level_up_bonus(player: &mut crate::ecs::bosses::BossMut<'_>) -> bool {
    let was_alive = player.boss_health.is_alive();
    player.boss_health.max += 40.0;
    if was_alive {
        player.boss_health.current = (player.boss_health.current + 30.0).min(player.boss_health.max);
    }
    player.boss_resistances.flat_armor += 0.5;
    was_alive
}

/// Applies a choice to the Boss with the given stable player ID.
pub fn apply_player_perk_choice_by_index(world: &mut World, player_id: PlayerId, choice_index: u8) -> bool {
    apply_player_perk_choice_by_index_with_presentation(&mut NoPresentation, world, player_id, choice_index)
}

pub fn apply_player_perk_choice_by_index_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, player_id: PlayerId, choice_index: u8) -> bool {
    let Some(actor) = world.bosses.index_of(player_id) else {
        return false;
    };
    let mut player = world.bosses.row_mut(actor);
    let Some(choice) = player.level_up_options.as_ref()
        .and_then(|options| options.get(usize::from(choice_index))).cloned()
    else {
        return false;
    };

    let keep_downed = if *player.pending_relic_choices > 0 {
        *player.pending_relic_choices -= 1;
        false
    } else if *player.pending_level_ups > 0 {
        *player.pending_level_ups -= 1;
        !apply_level_up_bonus(&mut player)
    } else {
        false
    };
    crate::ecs::systems::boss_ai::apply_perk_choice_with_presentation(presentation, world, actor, choice);
    let player = world.bosses.row_mut(actor);
    if keep_downed {
        player.boss_health.current = 0.0;
    }
    *player.level_up_options = None;
    true
}

pub const MAX_SOUL_LINK_LENGTH: f32 = 1000.0;

/// Living Bosses in authoritative roster order, including in a rotated guest view.
pub struct SoulLinkRing {
    slots: [usize; MAX_BOSSES],
    len: usize,
}

impl SoulLinkRing {
    pub fn from_bosses(bosses: &BossRoster) -> Self {
        let mut ring = Self { slots: [0; MAX_BOSSES], len: 0 };
        let first = bosses.index_of(PRIMARY_BOSS_ID).unwrap_or(0);
        for slot in (first..bosses.len()).chain(0..first) {
            if bosses.boss_health[slot].is_alive() {
                ring.slots[ring.len] = slot;
                ring.len += 1;
            }
        }
        ring
    }

    pub fn boss_slots(&self) -> &[usize] {
        &self.slots[..self.len]
    }

    pub fn edges(&self) -> impl ExactSizeIterator<Item = (usize, usize)> + '_ {
        let count = match self.len {
            0 | 1 => 0,
            2 => 1,
            count => count,
        };
        (0..count).map(|from| {
            let to = if from + 1 == self.len { 0 } else { from + 1 };
            (self.slots[from], self.slots[to])
        })
    }
}

/// Проверяет расстояние от точки p до отрезка ab.
pub fn dist_to_segment(p: Vec2, a: Vec2, b: Vec2) -> (f32, Vec2) {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq < 0.0001 {
        return (p.distance(a), a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    (p.distance(proj), proj)
}

/// Обновляет связующую Энергетическую цепь (Soul Link) между всеми живыми боссами.
/// Кольцевая топология, ограничение длины 1000 px, рассекающий урон мобам.
pub fn update_soul_link(world: &mut World, dt: f32) {
    update_soul_link_with_presentation(&mut NoPresentation, world, dt)
}

pub fn update_soul_link_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, dt: f32) {
    let ring = SoulLinkRing::from_bosses(&world.bosses);
    let edge_count = ring.edges().len();
    if edge_count == 0 {
        world.soul_link_tension = 0.0;
        return;
    }

    #[cfg(feature = "allocation-profile")]
    let xpbd_timing = scope(Section::Xpbd);
    let mut positions = [Vec2::ZERO; MAX_BOSSES];
    for &slot in ring.boss_slots() {
        positions[slot] = world.bosses.boss_pos[slot];
    }

    // 1. XPBD. The multipliers start fresh each tick and are shared across solver passes.
    let mut lambdas = [0.0f32; MAX_BOSSES];
    let safe_dt = dt.max(1e-4);
    const XPBD_COMPLIANCE: f32 = 0.0005;
    let alpha = XPBD_COMPLIANCE / (safe_dt * safe_dt);
    const XPBD_ITERS: usize = 4;

    for _ in 0..XPBD_ITERS {
        for (k, (ia, ib)) in ring.edges().enumerate() {
            let diff = positions[ib] - positions[ia];
            let dist = diff.length();
            if dist > MAX_SOUL_LINK_LENGTH || lambdas[k] < 0.0 {
                let c = dist - MAX_SOUL_LINK_LENGTH;
                let dir = if dist > 1e-5 { diff / dist } else { Vec2::X };
                // With two unit inverse masses the denominator is 2 + alpha.
                // The accumulated multiplier represents pull. Apply only the delta when unloading.
                let old_lambda = lambdas[k];
                let d_lambda = (-c - alpha * old_lambda) / (2.0 + alpha);
                let new_lambda = (old_lambda + d_lambda).min(0.0);
                let eff_d_lambda = new_lambda - old_lambda;
                lambdas[k] = new_lambda;
                positions[ia] -= dir * eff_d_lambda;
                positions[ib] += dir * eff_d_lambda;
            }
        }
    }

    // Записываем обновлённые позиции обратно в боссов и фиксируем нормированное натяжение [0..1+]
    let inv_dt_sq = 1.0 / (safe_dt * safe_dt);
    let mut max_tension = 0.0f32;
    for &lambda in &lambdas[..edge_count] {
        max_tension = max_tension.max((-lambda) * inv_dt_sq);
    }
    world.soul_link_tension = (max_tension / 200000.0).clamp(0.0, 2.0);

    for &slot in ring.boss_slots() {
        world.bosses.boss_pos[slot] = positions[slot];
    }

    #[cfg(feature = "allocation-profile")]
    drop(xpbd_timing);

    // 2. Рассекающий урон мобам, пересекающим цепь (Thick Supercover DDA вместо перебора 20к мобов)
    #[cfg(feature = "allocation-profile")]
    let _timing = scope(Section::SoulLinkDamage);
    let damage_slice = 260.0 * dt;
    let spatial_grid = &world.spatial_grid;
    let use_spatial = !spatial_grid.is_empty() && spatial_grid.len() == world.mobs.len();
    let mut mobs = world.mobs.health_geometry();
    let mob_positions = mobs.positions;

    let mut touched = false;
    for (ia, ib) in ring.edges() {
        let pos_a = positions[ia];
        let pos_b = positions[ib];

        if use_spatial {
            // Include even a fully enraged Hero (radius 160 + 14).
            spatial_grid.query_segment_thick(pos_a, pos_b, 176.0, |slot| {
                if let Some(&pos) = mob_positions.get(slot) {
                    touched |= slice_mob_on_soul_link(presentation, &mut mobs, slot, pos, pos_a, pos_b, damage_slice);
                }
            });
        } else {
            // An altar wave may have appended mobs since the last grid rebuild.
            // Keep the original slot order and bounds without rebuilding here.
            let min_x = pos_a.x.min(pos_b.x) - 180.0;
            let max_x = pos_a.x.max(pos_b.x) + 180.0;
            let min_y = pos_a.y.min(pos_b.y) - 180.0;
            let max_y = pos_a.y.max(pos_b.y) + 180.0;

            for (slot, &pos) in mob_positions.iter().enumerate() {
                if pos.x < min_x || pos.x > max_x || pos.y < min_y || pos.y > max_y {
                    continue;
                }
                touched |= slice_mob_on_soul_link(presentation, &mut mobs, slot, pos, pos_a, pos_b, damage_slice);
            }
        }
    }
    if touched { presentation.push_audio(AudioEvent::LinkContact); }
}

fn slice_mob_on_soul_link(
    presentation: &mut dyn PresentationSink,
    mobs: &mut MobHealthGeometry<'_>,
    slot: usize,
    pos: Vec2,
    a: Vec2,
    b: Vec2,
    damage: f32,
) -> bool {
    // Read live HP for each edge: an earlier contact may have killed this mob.
    if !mobs.health[slot].is_alive() {
        return false;
    }
    let (distance, hit_point) = dist_to_segment(pos, a, b);
    if distance <= mobs.radii[slot] + 14.0 {
        // Link XP is shared via the gem. Personal effects retain the last positive Boss hit.
        mobs.health[slot].take_damage(damage);
        presentation.cue(Cue::SoulLinkSpark { pos: hit_point, toward: pos });
        return damage > 0.0;
    }
    false
}

/// Ticks cooldowns and per-player damage telemetry for AI co-op Bosses when callers
/// advance actions directly (`apply_boss_action`) without calling `update_boss_ai`/`update_player_boss`.
pub fn tick_coop_boss_timers(world: &mut World, dt: f32) {
    for player in world.bosses.others_mut() {
        if *player.human_controlled {
            continue;
        }
        *player.boss_dash_cooldown = (*player.boss_dash_cooldown - dt).max(0.0);
        *player.boss_invulnerable_timer = (*player.boss_invulnerable_timer - dt).max(0.0);
        player.boss_inventory.perk_announcement_timer =
            (player.boss_inventory.perk_announcement_timer - dt).max(0.0);
        player.boss_inventory.update_damage_decay(dt);
    }
}

/// Evaluates Boss effects in roster order with structures between the first and second actor.
pub fn update_all_boss_effects(world: &mut World, dt: f32) {
    update_all_boss_effects_with_presentation(&mut NoPresentation, world, dt)
}

pub fn update_all_boss_effects_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, dt: f32) {
    for actor in 0..world.bosses.len() {
        apply_pending_level_ups_with_presentation(presentation, world, actor);
        let boss = world.bosses.row_mut(actor);
        if let Some((_, _, timer)) = &mut *boss.death_ray_active {
            *timer -= dt;
            if *timer <= 0.0 {
                *boss.death_ray_active = None;
            }
        }
        if world.bosses.boss_health[actor].is_alive() {
            crate::ecs::systems::meditation::update_meditation_with_presentation(presentation, world, actor, dt);
            crate::ecs::systems::skills::update_skills_with_presentation(presentation, world, actor, dt);
        }
        if actor == 0 {
            crate::ecs::systems::skills::update_world_structures_with_presentation(presentation, world, dt);
        }
    }
    crate::ecs::systems::skills::update_enemy_mob_attacks_with_presentation(presentation, world, dt);
    update_soul_link_with_presentation(presentation, world, dt);
    crate::ecs::systems::skills::update_black_holes_with_presentation(presentation, world, dt);
    crate::ecs::systems::skills::update_heroes_and_clones_with_presentation(presentation, world, dt);
}

#[cfg(test)]
#[test]
fn death_ray_counts_down_after_its_boss_is_downed() {
    let mut world = World::seeded(7, true);
    let boss = world.bosses.row_mut(0);
    boss.boss_health.current = 0.0;
    *boss.death_ray_active = Some((Vec2::ZERO, Vec2::X, 0.075));

    update_all_boss_effects(&mut world, 0.05);
    assert!(world.bosses.death_ray_active[0].is_some());
    update_all_boss_effects(&mut world, 0.05);
    assert!(world.bosses.death_ray_active[0].is_none());
}

/// Applies queued level-ups across the roster.
pub fn apply_all_pending_level_ups(world: &mut World) {
    apply_all_pending_level_ups_with_presentation(&mut NoPresentation, world)
}

pub fn apply_all_pending_level_ups_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World) {
    for actor in 0..world.bosses.len() {
        apply_pending_level_ups_with_presentation(presentation, world, actor);
    }
}

/// Runs collision, damage, XP pickup and death processing once per tick for all Boss actors.
pub fn update_all_boss_combat(world: &mut World, dt: f32) {
    update_all_boss_combat_with_presentation(&mut NoPresentation, world, dt)
}

pub fn update_all_boss_combat_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, dt: f32) {
    if world.any_boss_alive() {
        crate::ecs::systems::combat::update_combat_with_presentation(presentation, world, dt);
    } else {
        // The match ends here, so no later tick can drain these tick-local indices.
        world.damage_queue.clear();
        world.scratch.damage_drains.clear();
    }
}

#[cfg(test)]
#[test]
fn terminal_combat_discards_tick_local_hits() {
    use crate::ecs::components::combat::{DamagePacket, DamageType};
    use crate::ecs::world::MobEntity;

    let mut world = World::seeded(7, true);
    world.mobs.push(MobEntity::new_test(101, Vec2::new(100.0, 100.0), 1));
    world.damage_queue.push(DamagePacket::mob(None, 0, 101, 25.0, DamageType::True, 1.0));
    world.bosses.boss_health[0].current = 0.0;
    let queue_capacity = world.damage_queue.capacity();
    let mob_health = world.mobs.row(0).health.current;

    update_all_boss_combat(&mut world, 0.05);

    assert!(world.damage_queue.is_empty());
    assert_eq!(world.damage_queue.capacity(), queue_capacity);
    assert_eq!(world.mobs.row(0).health.current, mob_health);
}

/// Runs movement, co-op environment hazards, global combat, and revives in canonical tick order.
pub fn update_post_effects_tick(world: &mut World, dt: f32) {
    update_post_effects_tick_with_presentation(&mut NoPresentation, world, dt)
}

pub fn update_post_effects_tick_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, dt: f32) {
    update_post_effects_tick_inner(presentation, world, dt,
        #[cfg(feature = "state-observer")]
        None,
    );
}

pub(super) fn update_post_effects_tick_inner(
    presentation: &mut dyn PresentationSink, world: &mut World, dt: f32,
    #[cfg(feature = "state-observer")]
    mut observer: Option<&mut crate::ecs::observer::FileObserver>,
) {
    #[cfg(feature = "allocation-profile")]
    crate::allocation_profile::begin_phase(crate::allocation_profile::Phase::Movement);
    crate::ecs::systems::movement::update_movement_with_presentation(presentation, world, dt);
    update_coop_boss_environment(world, dt);
    #[cfg(feature = "state-observer")]
    if let Some(obs) = observer.as_deref_mut() { obs.active(world, crate::ecs::observer::Barrier::MovementDone); }
    #[cfg(feature = "allocation-profile")]
    crate::allocation_profile::begin_phase(crate::allocation_profile::Phase::Combat);
    update_all_boss_combat_with_presentation(presentation, world, dt);
    #[cfg(feature = "state-observer")]
    if let Some(obs) = observer.as_deref_mut() { obs.active(world, crate::ecs::observer::Barrier::CombatDone); }
    #[cfg(feature = "allocation-profile")]
    crate::allocation_profile::begin_phase(crate::allocation_profile::Phase::Revives);
    update_revives_with_presentation(presentation, world, dt);
    #[cfg(feature = "state-observer")]
    if let Some(obs) = observer { obs.active(world, crate::ecs::observer::Barrier::RevivesDone); }
}

/// Applies the same Director poison, altar miasma and wall collision to each additional player.
pub fn update_coop_boss_environment(world: &mut World, dt: f32) {
    let pestilence = world.directors.first().map_or(0, |director| director.grade_pestilence);
    let miasma_rad_sq = 160.0 * 160.0;

    for mut player in world.bosses.others_mut() {
        if !player.boss_health.is_alive() { continue; }
        if *player.boss_poison_timer > 0.0 {
            *player.boss_poison_timer = (*player.boss_poison_timer - dt).max(0.0);
            world.total_damage_dealt_to_boss += player.apply_poison_hazard(*player.boss_poison_dps, dt);
            if *player.boss_poison_timer <= 0.0 { *player.boss_poison_dps = 0.0; }
        }
        let structures = &world.structures;
        if pestilence > 0 {
            let in_altar_miasma = structures.structure_type.iter().enumerate().any(|(slot, &kind)| {
                crate::content::structures::is_altar_structure_type(kind)
                    && structures.health[slot].is_alive()
                    && structures.pos[slot].distance_squared(*player.boss_pos) < miasma_rad_sq
            });
            if in_altar_miasma {
                let dps = 10.0 + pestilence as f32 * 2.5;
                world.total_damage_dealt_to_boss += player.apply_poison_hazard(dps, dt);
            }
        }
        for slot in super::arena::living_wall_slots(structures) {
            if let Some((pos, _)) = super::arena::separate(*player.boss_pos, structures.pos[slot], structures.radius[slot]) {
                *player.boss_pos = pos;
            }
        }
    }
}

/// Progresses revive channels for downed Boss players. A dead player's XP and
/// inventory stay on their player state; reviving only restores a portion of HP.
pub fn update_revives(world: &mut World, dt: f32) {
    update_revives_with_presentation(&mut NoPresentation, world, dt)
}

pub fn update_revives_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, dt: f32) {
    let mut alive_positions = [Vec2::ZERO; MAX_BOSSES];
    let mut alive_count = 0;
    // A player revived here becomes eligible to help on the next tick.
    for player in world.bosses.iter().filter(|player| player.boss_health.is_alive()) {
        alive_positions[alive_count] = player.boss_pos;
        alive_count += 1;
    }
    let alive_slice = &alive_positions[..alive_count];

    for actor in 0..world.bosses.len() {
        let player = world.bosses.row_mut(actor);
        if player.boss_health.is_alive()
            || !alive_slice.iter().any(|pos| pos.distance_squared(*player.boss_pos) <= REVIVE_RADIUS * REVIVE_RADIUS)
        {
            if *player.revive_progress > 0.0 && !player.boss_health.is_alive() {
                presentation.push_audio(AudioEvent::ReviveBreak);
            }
            *player.revive_progress = 0.0;
            continue;
        }

        if *player.revive_progress == 0.0 && dt > 0.0 { presentation.push_audio(AudioEvent::ReviveStart); }
        *player.revive_progress += dt;
        if *player.revive_progress >= REVIVE_SECONDS {
            player.boss_health.current = (player.boss_health.max * REVIVE_HEALTH_FRACTION).max(1.0);
            *player.boss_invulnerable_timer = 1.0;
            presentation.push_audio(AudioEvent::ReviveDone);
            *player.revive_progress = 0.0;
            let pos = *player.boss_pos;
            presentation.add_floating_text(pos, format_args!("СОЮЗНИК ВОСКРЕШЁН"), Tint::SkyBlue, 1.5);
        }
    }
}

#[cfg(test)]
#[path = "coop/soul_link_tests.rs"]
mod soul_link_tests;

#[cfg(test)]
mod tests {
    use crate::ecs::world::MobEntity;
    use super::*;
    use crate::ecs::components::combat::Health;
    use crate::ecs::components::inventory::PerkChoice;

    #[test]
    fn newly_revived_boss_can_help_on_the_next_tick_with_stable_ids() {
        let mut world = World::seeded(9, true);
        world.bosses.boss_pos[0] = Vec2::new(1000.0, 1000.0);
        world.add_coop_boss(7, Vec2::new(1040.0, 1000.0), "downed", 0);
        world.add_coop_boss(3, Vec2::new(1080.0, 1000.0), "helper", 0);
        world.bosses.boss_health[0].current = 0.0;
        let downed = world.boss_by_id_mut(7).unwrap();
        downed.boss_health.current = 0.0;
        *downed.revive_progress = REVIVE_SECONDS - 0.01;
        *downed.pending_level_ups = 2;

        update_revives(&mut world, 0.05);
        let recovered = world.boss_by_id(7).unwrap();
        assert!(recovered.boss_health.is_alive());
        assert_eq!(recovered.boss_invulnerable_timer, 1.0);
        assert_eq!(recovered.pending_level_ups, 2);
        assert_eq!(world.bosses.revive_progress[0], 0.0);

        update_revives(&mut world, 0.05);
        assert_eq!(world.bosses.revive_progress[0], 0.05);
        assert_eq!(world.bosses.index_of(7), Some(1));
        assert_eq!(world.bosses.index_of(3), Some(2));
    }

    #[test]
    fn test_dist_to_segment() {
        let a = Vec2::new(0.0, 0.0);
        let b = Vec2::new(100.0, 0.0);

        // Point directly in the middle
        let (dist, proj) = dist_to_segment(Vec2::new(50.0, 10.0), a, b);
        assert!((dist - 10.0).abs() < 0.001);
        assert_eq!(proj, Vec2::new(50.0, 0.0));

        // Point before start a
        let (dist_before, proj_before) = dist_to_segment(Vec2::new(-20.0, 0.0), a, b);
        assert!((dist_before - 20.0).abs() < 0.001);
        assert_eq!(proj_before, a);

        // Point after end b
        let (dist_after, proj_after) = dist_to_segment(Vec2::new(130.0, 0.0), a, b);
        assert!((dist_after - 30.0).abs() < 0.001);
        assert_eq!(proj_after, b);
    }

    #[test]
    fn test_soul_link_physics_and_slicing_damage() {
        let mut world = World::new();
        world.is_headless = true;
        // Boss 1 at (0, 0)
        world.bosses.boss_pos[0] = Vec2::new(0.0, 0.0);

        // Boss 2 at (1200, 0) -> distance 1200 > MAX_SOUL_LINK_LENGTH (1000)
        world.add_coop_boss(2, Vec2::new(1200.0, 0.0), "Boss2".to_string(), 0);

        // Place a mob right on the soul link line at (500, 5) with HP 100
        let mob_id = world.alloc_id();
        let mut mob = MobEntity::new_test(mob_id, Vec2::new(500.0, 5.0), 1);
        mob.health = Health::new(100.0);
        mob.radius = 12.0;
        world.mobs.push(mob);

        // Update soul link for dt = 0.1
        update_soul_link(&mut world, 0.1);

        // 1. Bosses should be pulled closer together
        assert!(world.bosses.boss_pos[0].x > 0.0, "Boss 1 should be pulled towards Boss 2");
        assert!(world.bosses.boss_pos[1].x < 1200.0, "Boss 2 should be pulled towards Boss 1");
        let new_dist = (world.bosses.boss_pos[1] - world.bosses.boss_pos[0]).length();
        assert!(new_dist < 1200.0, "Distance between bosses should decrease due to tether");

        // 2. Mob on the link line should take slicing damage (260 * 0.1 = 26 damage)
        assert!(world.mobs.row(0).health.current < 100.0, "Mob on soul link must take slicing damage");
        let dmg = 100.0 - world.mobs.row(0).health.current;
        assert!((dmg - 26.0).abs() < 0.01, "Expected ~26 damage, got {}", dmg);
    }

    #[test]
    fn test_soul_link_ring_topology_closes_on_boss_death() {
        let mut world = World::new();
        world.is_headless = true;
        world.bosses.boss_pos[0] = Vec2::new(0.0, 0.0);
        world.add_coop_boss(2, Vec2::new(500.0, 0.0), "Boss2".to_string(), 0);
        world.add_coop_boss(3, Vec2::new(250.0, 400.0), "Boss3".to_string(), 0);

        // All 3 alive: living count = 3
        assert_eq!(world.living_boss_count(), 3);

        // Kill Boss 2
        world.bosses.boss_health[1].current = 0.0;
        assert_eq!(world.living_boss_count(), 2);

        // Place mob on segment between Boss 1 (0,0) and Boss 3 (250, 400)
        let mid = (world.bosses.boss_pos[0] + world.bosses.boss_pos[2]) * 0.5;
        let mob_id = world.alloc_id();
        let mut mob = MobEntity::new_test(mob_id, mid, 1);
        mob.health = Health::new(100.0);
        mob.radius = 12.0;
        world.mobs.push(mob);

        update_soul_link(&mut world, 0.1);

        // Direct link between Boss 1 and Boss 3 is active and slices the mob!
        assert!(world.mobs.row(0).health.current < 100.0, "Soul link must connect remaining living bosses in a ring");
    }

    #[test]
    fn soul_link_death_shares_gem_xp_and_retains_attributed_hit_effects() {
        use crate::ecs::components::inventory::{WeaponSlot, WeaponType};

        for assisted in [false, true] {
            for rebuilt_grid in [false, true] {
                let mut world = World::seeded(42, true);
                world.bosses.boss_pos[0] = Vec2::new(1000.0, 1000.0);
                assert!(world.add_coop_boss(7, Vec2::new(1500.0, 1000.0), "ally", 0));
                world.bosses.boss_health[1].current = 100.0;
                world.bosses.boss_inventory[1].weapons.push(WeaponSlot {
                    kind: WeaponType::SoulFeast,
                    level: 1,
                    cooldown_timer: 99.0,
                    base_cooldown: 1.0,
                    damage: 1.0,
                    is_evolved: true,
                    limit_break_level: 0,
                    bonus_projectiles: 0,
                });
                let id = world.alloc_id();
                let mut mob = MobEntity::new_test(id, Vec2::new(1030.0, 1000.0), 1);
                mob.health = Health::new(10.0);
                if assisted {
                    mob.health.take_attributed_damage(5.0, &mut mob.last_hit_boss_id, Some(7));
                }
                world.mobs.push(mob);
                if rebuilt_grid {
                    world.rebuild_spatial_grid();
                }

                update_soul_link(&mut world, 0.05);
                assert!(!world.mobs.row(0).health.is_alive());
                assert_eq!(world.mobs.row(0).last_hit_boss_id, assisted.then_some(7));

                update_all_boss_combat(&mut world, 0.05);
                assert!(world.mobs.is_empty());
                assert!(world.gems.is_empty());
                let expected_share = if assisted { 3.6 * 1.25 / 2.0 } else { 3.6 / 2.0 };
                for boss in world.bosses.iter() {
                    assert_eq!(boss.boss_inventory.current_xp, expected_share);
                }
                assert_eq!(world.bosses.boss_health[1].current, if assisted { 103.5 } else { 100.0 });
            }
        }
    }

    #[test]
    fn soul_link_xpbd_matrix_bounds_extension_and_center_drift() {
        fn center(bosses: &BossRoster) -> (f64, f64) {
            let (sum_x, sum_y) = bosses.iter().fold((0.0, 0.0), |(x, y), boss| {
                (x + f64::from(boss.boss_pos.x), y + f64::from(boss.boss_pos.y))
            });
            (sum_x / bosses.len() as f64, sum_y / bosses.len() as f64)
        }

        fn max_extension(bosses: &BossRoster) -> f32 {
            SoulLinkRing::from_bosses(bosses)
                .edges()
                .map(|(a, b)| bosses.boss_pos[a].distance(bosses.boss_pos[b]) - MAX_SOUL_LINK_LENGTH)
                .fold(0.0, f32::max)
        }

        eprintln!("bosses,dt,initial_extension,peak_extension,settled_extension,peak_tension,peak_center_drift");
        for count in [2, 3, MAX_BOSSES] {
            for dt in [1.0f32 / 120.0, 1.0 / 60.0, 0.05, 1.0] {
                let mut world = World::seeded(42, true);
                let angle_step = std::f32::consts::TAU / count as f32;
                let polygon_radius = 1400.0 / (2.0 * (angle_step * 0.5).sin());
                for slot in 0..count {
                    let (sin, cos) = (angle_step * slot as f32).sin_cos();
                    let pos = Vec2::splat(5000.0) + Vec2::new(cos, sin) * polygon_radius;
                    if slot == 0 {
                        world.bosses.boss_pos[0] = pos;
                    } else {
                        assert!(world.add_coop_boss((slot + 1) as PlayerId, pos, "ally", 0));
                    }
                }
                let (start_x, start_y) = center(&world.bosses);
                let initial_extension = max_extension(&world.bosses);
                let mut peak_extension = 0.0f32;
                let mut peak_tension = 0.0f32;
                let mut peak_drift = 0.0f64;
                for step in 0..180 {
                    update_soul_link(&mut world, dt);
                    assert!(world.bosses.iter().all(|boss| boss.boss_pos.is_finite()));
                    assert!((0.0..=2.0).contains(&world.soul_link_tension));
                    let extension = max_extension(&world.bosses);
                    peak_extension = peak_extension.max(extension);
                    peak_tension = peak_tension.max(world.soul_link_tension);
                    let (x, y) = center(&world.bosses);
                    peak_drift = peak_drift.max((x - start_x).hypot(y - start_y));
                    if step == 0 && count == 2 {
                        let alpha = 0.0005 / dt.powi(2);
                        let expected_extension = initial_extension * alpha / (2.0 + alpha);
                        let expected_tension = (initial_extension / (2.0 + alpha)
                            / (dt.powi(2) * 200000.0)).clamp(0.0, 2.0);
                        assert!((extension - expected_extension).abs() < 0.002);
                        assert!((world.soul_link_tension - expected_tension).abs() < 0.000002);
                    }
                }
                let settled_extension = max_extension(&world.bosses);
                eprintln!("{count},{dt:.6},{initial_extension:.3},{peak_extension:.3},{settled_extension:.3},{peak_tension:.6},{peak_drift:.6}");
                assert!(peak_extension < initial_extension, "peak extension for {count} Bosses at dt={dt}");
                assert!(settled_extension < 1.0, "extension for {count} Bosses at dt={dt}");
                assert!(peak_tension > 0.0, "tension for {count} Bosses at dt={dt}");
                assert!(peak_drift < 0.02, "center drift for {count} Bosses at dt={dt}");
            }
        }
    }

    #[test]
    fn test_player_perk_selection_by_index() {
        use crate::ecs::components::inventory::{PassiveType, WeaponType};

        let mut world = World::new();
        world.bosses.pending_level_ups[0] = 1;
        world.bosses.level_up_options[0] = Some(vec![
            PerkChoice::UpgradeWeapon(WeaponType::ChainLightning),
            PerkChoice::UpgradePassive(PassiveType::FrenzyIchor),
            PerkChoice::UpgradePassive(PassiveType::MartyrVanguard),
        ]);

        // Primary Boss (1) chooses index 1 (FrenzyIchor)
        assert!(!apply_player_perk_choice_by_index(&mut world, 1, 99));
        assert!(apply_player_perk_choice_by_index(&mut world, 1, 1));

        assert_eq!(world.bosses.pending_level_ups[0], 0);
        assert!(world.bosses.level_up_options[0].is_none());
        assert!(world.bosses.boss_inventory[0].has_passive(PassiveType::FrenzyIchor));

        // Test for co-op player (player_id 2)
        world.add_coop_boss(2, Vec2::new(100.0, 100.0), "CoopPlayer".to_string(), 0);
        world.bosses.pending_level_ups[1] = 1;
        world.bosses.level_up_options[1] = Some(vec![
            PerkChoice::UpgradePassive(PassiveType::MartyrVanguard),
        ]);

        assert!(apply_player_perk_choice_by_index(&mut world, 2, 0));
        assert_eq!(world.bosses.pending_level_ups[1], 0);
        assert!(world.bosses.level_up_options[1].is_none());
        assert!(world.bosses.boss_inventory[1].has_passive(PassiveType::MartyrVanguard));
    }

    #[test]
    fn test_boss_xp_scaling_and_relic_flow() {
        use crate::ecs::components::inventory::{BossInventory, PassiveSlot, PassiveType, PerkChoice};
        use crate::content::passives::is_legendary_relic;

        // 1. Проверяем стартовый порог 65 XP и скейлинг 1.3
        let mut inv = BossInventory::new();
        assert_eq!(inv.xp_to_next_level, 65.0);
        let l_up = inv.add_xp(65.0);
        assert_eq!(l_up, 1);
        assert_eq!(inv.level, 2);
        assert_eq!(inv.xp_to_next_level, 85.0); // round(65.0 * 1.30) = 85.0

        let l_up2 = inv.add_xp(85.0);
        assert_eq!(l_up2, 1);
        assert_eq!(inv.level, 3);
        assert_eq!(inv.xp_to_next_level, 110.0); // round(85.0 * 1.30) = 110.0

        // 2. Проверяем, что при обычном level-up НОВЫЕ реликвии не выпадают
        let fresh_inv = BossInventory::new();
        for _ in 0..10 {
            let options = crate::ecs::systems::boss_ai::generate_perk_choices(&fresh_inv);
            for opt in &options {
                if let PerkChoice::UpgradePassive(kind) = opt {
                    assert!(
                        !is_legendary_relic(*kind),
                        "Normal level-up must not offer new legendary relics! Found: {:?}",
                        kind
                    );
                }
            }
        }

        // 3. Проверяем, что уже имеющуюся реликвию (полученную из Обелиска) МОЖНО прокачивать на level-up
        let mut inv_with_relic = BossInventory::new();
        inv_with_relic.passives.push(PassiveSlot {
            kind: PassiveType::RevivalPhylactery,
            level: 1,
        });
        let mut found_upgrade = false;
        for _ in 0..150 {
            let options = crate::ecs::systems::boss_ai::generate_perk_choices(&inv_with_relic);
            if options.iter().any(|o| matches!(o, PerkChoice::UpgradePassive(PassiveType::RevivalPhylactery))) {
                found_upgrade = true;
                break;
            }
        }
        assert!(found_upgrade, "Owned relic must be upgradeable via normal level-up");

        // 4. Проверяем генерацию выбора реликвий из Обелиска (generate_relic_choices)
        let relic_options = crate::ecs::systems::boss_ai::generate_relic_choices(&fresh_inv);
        assert_eq!(relic_options.len(), 3);
        for opt in &relic_options {
            if let PerkChoice::UpgradePassive(kind) = opt {
                assert!(is_legendary_relic(*kind), "Obelisk relic choices must be legendary relics");
            }
        }
    }

    #[test]
    fn test_soul_link_xpbd_lag_stability_and_thick_dda() {
        let mut world = World::new();
        world.is_headless = true;
        world.bosses.boss_pos[0] = Vec2::new(5000.0, 5000.0);
        world.add_coop_boss(2, Vec2::new(6400.0, 5000.0), "Boss2".to_string(), 0); // dist = 1400 > 1000

        // Моб 0 прямо на луче (в центре, x=5700, y=5008)
        let id_on = world.alloc_id();
        let mut mob_on = MobEntity::new_test(id_on, Vec2::new(5700.0, 5008.0), 1);
        mob_on.health = Health::new(500.0);
        mob_on.radius = 12.0;
        world.mobs.push(mob_on);

        // Добавляем 1000 далёких фоновых мобов, которых Thick DDA обязан проигнорировать
        for i in 0..1000usize {
            let id = world.alloc_id();
            let pos = Vec2::new(8000.0 + (i % 50) as f32 * 40.0, 8000.0 + (i / 50) as f32 * 40.0);
            world.mobs.push(MobEntity::new_test(id, pos, 1));
        }
        world.rebuild_spatial_grid();

        // Огромный спайк dt = 1.0 сек: XPBD НЕ должен перелететь и взорвать позиции!
        update_soul_link(&mut world, 1.0);

        let new_dist = (world.bosses.boss_pos[1] - world.bosses.boss_pos[0]).length();
        assert!(
            new_dist >= MAX_SOUL_LINK_LENGTH - 1.0 && new_dist <= 1010.0,
            "XPBD must stably clamp near MAX_SOUL_LINK_LENGTH without overshoot on large dt, got {}",
            new_dist
        );
        assert!(world.soul_link_tension > 0.0, "XPBD must report positive tether tension when taut");
        assert!(world.mobs.row(0).health.current < 500.0, "Thick DDA must slice mob on link");
        assert!(
            (world.mobs.row(1).health.current - world.mobs.row(1).health.max).abs() < 1e-4,
            "Distant mobs must not take slicing damage"
        );
    }

    #[test]
    fn test_soul_link_xpbd_unilateral_slack_and_ring_relaxation() {
        // 1. Слабые / ненатянутые звенья (dist < MAX_SOUL_LINK_LENGTH) не должны расталкивать боссов
        let mut world = World::new();
        world.is_headless = true;
        world.bosses.boss_pos[0] = Vec2::new(1000.0, 1000.0);
        world.add_coop_boss(2, Vec2::new(1400.0, 1000.0), "SlackBoss".to_string(), 0);
        update_soul_link(&mut world, 0.05);
        assert_eq!(world.bosses.boss_pos[0], Vec2::new(1000.0, 1000.0));
        assert_eq!(world.bosses.boss_pos[1], Vec2::new(1400.0, 1000.0));
        assert_eq!(world.soul_link_tension, 0.0);

        // 2. Кольцо из 3 боссов, где ребро (0, 1) изначально чуть натянуто (1040 > 1000),
        // а ребро (1, 2) (1500) стягивает (1) к (2) и (0), ослабляя звено (0, 1) (< 1000).
        // Унилатеральный XPBD с (new_lambda - old_lambda) обязан полностью разгрузить
        // ослабленное ребро (0, 1), вернув B0 ровно в (0, 0), и сойтись на следующих тиках.
        let mut ring = World::new();
        ring.is_headless = true;
        ring.bosses.boss_pos[0] = Vec2::new(0.0, 0.0);
        ring.add_coop_boss(2, Vec2::new(1040.0, 0.0), "B1".to_string(), 0);
        ring.add_coop_boss(3, Vec2::new(-460.0, 0.0), "B2".to_string(), 0);
        update_soul_link(&mut ring, 0.05);

        let p0 = ring.bosses.boss_pos[0];
        let p1 = ring.bosses.boss_pos[1];
        let p2 = ring.bosses.boss_pos[2];
        assert!(p0.is_finite() && p1.is_finite() && p2.is_finite());
        assert!(
            p0.distance(Vec2::ZERO) < 1e-3,
            "Slackened edge (0,1) must release B0 back to origin via (new_lambda - old_lambda), got {:?}",
            p0
        );
        assert!(p0.distance(p1) <= MAX_SOUL_LINK_LENGTH, "Edge (0,1) should be slack: {}", p0.distance(p1));
        assert!(p1.distance(p2) <= 1050.0, "Edge (1,2) single-step compliant bound exceeded: {}", p1.distance(p2));
        assert!(p2.distance(p0) <= MAX_SOUL_LINK_LENGTH, "Edge (2,0) exceeded limit: {}", p2.distance(p0));

        // За несколько тиков мягкая податливость XPBD полностью сжимает и ребро (1, 2) <= MAX_SOUL_LINK_LENGTH + 1
        for _ in 0..4 {
            update_soul_link(&mut ring, 0.05);
        }
        let f0 = ring.bosses.boss_pos[0];
        let f1 = ring.bosses.boss_pos[1];
        let f2 = ring.bosses.boss_pos[2];
        assert!(f1.distance(f2) <= MAX_SOUL_LINK_LENGTH + 1.0, "Edge (1,2) did not converge: {}", f1.distance(f2));
        assert!(f0.distance(f1) > 400.0, "Relaxed edge should not over-collapse: {}", f0.distance(f1));
    }

    #[test]
    fn test_coop_crit_and_lifesteal_belong_to_projectile_owner() {
        use crate::ecs::components::inventory::{PassiveSlot, PassiveType, WeaponSlot, WeaponType};

        crate::core::rand::seed(42);
        let mut world = World::new();
        world.is_headless = true;

        // Boss 1 далеко, БЕЗ оружия, но с максимальным критом и OccultPrism
        world.bosses.boss_pos[0] = Vec2::new(1000.0, 1000.0);
        world.bosses.boss_health[0].current = 500.0;
        world.bosses.boss_inventory[0].weapons.clear();
        world.bosses.boss_inventory[0].passives.push(PassiveSlot { kind: PassiveType::FortuneCoin, level: 5 });
        world.bosses.boss_inventory[0].passives.push(PassiveSlot { kind: PassiveType::GoldenSeal, level: 1 });
        world.bosses.boss_inventory[0].passives.push(PassiveSlot { kind: PassiveType::FateWeaver, level: 1 });
        world.bosses.boss_inventory[0].passives.push(PassiveSlot { kind: PassiveType::OccultPrism, level: 1 });

        // Boss 2 (id = 2) стреляет BloodHarvest (100 физ. урона, 20% вампиризма), БЕЗ крита и БЕЗ OccultPrism
        world.add_coop_boss(2, Vec2::new(5000.0, 5000.0), "Boss2".to_string(), 0);
        world.bosses.boss_health[1].current = 500.0;
        world.bosses.boss_inventory[1].weapons = vec![WeaponSlot {
            kind: WeaponType::BloodHarvest,
            level: 1,
            cooldown_timer: 0.0,
            base_cooldown: 10.0,
            damage: 100.0,
            is_evolved: true,
            limit_break_level: 0,
            bonus_projectiles: 0,
        }];

        // Моб на +86px по +X (4 тика * 21px = 84px, dist=2px < 22px; соседние лучи на 60px в стороне; на тике 3 x=63px, dist=23 > 22)
        let mob_id = world.alloc_id();
        let mut mob = MobEntity::new_test(mob_id, Vec2::new(5086.0, 5000.0), 1);
        mob.health = Health::new(1000.0);
        mob.resistances = Default::default();
        mob.speed = 0.0;
        world.mobs.push(mob);
        world.rebuild_spatial_grid();

        for _ in 0..4 {
            update_all_boss_effects(&mut world, 0.05);
            crate::ecs::systems::movement::update_movement(&mut world, 0.05);
            update_all_boss_combat(&mut world, 0.05);
        }

        let mob_dmg_taken = 1000.0 - world.mobs.iter().find(|m| m.id == mob_id).unwrap().health.current;
        assert!(
            (mob_dmg_taken - 100.0).abs() < 1e-3,
            "Boss 2 has 0% crit, so mob must take 100 damage (not Boss 1's crit), got {}",
            mob_dmg_taken
        );
        assert!(
            (world.bosses.boss_health[0].current - 500.0).abs() < 1e-3,
            "Boss 1 did not fire anything and must NOT heal from Boss 2's projectile, got HP {}",
            world.bosses.boss_health[0].current
        );
        assert!(
            (world.bosses.boss_health[1].current - 520.0).abs() < 1e-3,
            "Boss 2 must receive 20% BloodHarvest lifesteal (+20 HP), got HP {}",
            world.bosses.boss_health[1].current
        );
    }

    #[test]
    fn test_coop_simultaneous_hits_split_crit_and_lifesteal_correctly() {
        use crate::ecs::components::inventory::{PassiveSlot, PassiveType, WeaponSlot, WeaponType};

        crate::core::rand::seed(12345);
        let mut world = World::new();
        world.is_headless = true;

        // Boss 1: ArcaneScepter (32 True dmg), 0% крита, OccultPrism (6% lifesteal -> 1.92 HP)
        world.bosses.boss_pos[0] = Vec2::new(1000.0, 1000.0);
        world.bosses.boss_health[0].current = 500.0;
        world.bosses.boss_inventory[0].weapons = vec![WeaponSlot {
            kind: WeaponType::ArcaneScepter,
            level: 1,
            cooldown_timer: 0.0,
            base_cooldown: 10.0,
            damage: 32.0,
            is_evolved: false,
            limit_break_level: 0,
            bonus_projectiles: 0,
        }];
        world.bosses.boss_inventory[0].passives.push(PassiveSlot { kind: PassiveType::OccultPrism, level: 1 });

        // Boss 2: BloodHarvest (100 Phys dmg, 20% lifesteal), max crit + FateWeaver, NO OccultPrism
        world.add_coop_boss(2, Vec2::new(5000.0, 5000.0), "Boss2".to_string(), 0);
        world.bosses.boss_health[1].current = 500.0;
        world.bosses.boss_inventory[1].weapons = vec![WeaponSlot {
            kind: WeaponType::BloodHarvest,
            level: 1,
            cooldown_timer: 0.0,
            base_cooldown: 10.0,
            damage: 100.0,
            is_evolved: true,
            limit_break_level: 0,
            bonus_projectiles: 0,
        }];
        world.bosses.boss_inventory[1].passives.push(PassiveSlot { kind: PassiveType::FortuneCoin, level: 5 });
        world.bosses.boss_inventory[1].passives.push(PassiveSlot { kind: PassiveType::GoldenSeal, level: 1 });
        world.bosses.boss_inventory[1].passives.push(PassiveSlot { kind: PassiveType::FateWeaver, level: 1 });

        let id_a = world.alloc_id();
        let mut mob_a = MobEntity::new_test(id_a, Vec2::new(1086.0, 1000.0), 1);
        mob_a.health = Health::new(1000.0);
        mob_a.resistances = Default::default();
        mob_a.speed = 0.0;
        world.mobs.push(mob_a);

        let id_b = world.alloc_id();
        let mut mob_b = MobEntity::new_test(id_b, Vec2::new(5086.0, 5000.0), 1);
        mob_b.health = Health::new(1000.0);
        mob_b.resistances = Default::default();
        mob_b.speed = 0.0;
        world.mobs.push(mob_b);
        world.rebuild_spatial_grid();

        for _ in 0..4 {
            update_all_boss_effects(&mut world, 0.05);
            crate::ecs::systems::movement::update_movement(&mut world, 0.05);
            update_all_boss_combat(&mut world, 0.05);
        }

        let dmg_a = 1000.0 - world.mobs.iter().find(|m| m.id == id_a).unwrap().health.current;
        let dmg_b = 1000.0 - world.mobs.iter().find(|m| m.id == id_b).unwrap().health.current;
        assert!((dmg_a - 32.0).abs() < 1e-3, "Boss 1 has 0% crit, expected 32 dmg, got {}", dmg_a);
        assert!(
            (dmg_b - 240.0).abs() < 1e-3,
            "Boss 2 has GoldenSeal (+20% dmg) + max crit -> expected 240 dmg, got {}",
            dmg_b
        );
        assert!(
            (world.bosses.boss_health[0].current - (500.0 + 32.0 * 0.06)).abs() < 1e-2,
            "Boss 1 must heal only 6% of its own 32 dmg (501.92), got {}",
            world.bosses.boss_health[0].current
        );
        assert!(
            (world.bosses.boss_health[1].current - (500.0 + dmg_b * 0.20)).abs() < 1e-2,
            "Boss 2 must heal 20% of its own crit dmg, got {}",
            world.bosses.boss_health[1].current
        );
    }

    #[test]
    fn test_coop_structure_contribution_and_kill_reward_ownership() {
        use crate::ecs::components::inventory::{WeaponSlot, WeaponType};

        let mut world = World::new();
        world.is_headless = true;

        // Boss 1 далеко без оружия и без SoulFeast
        world.bosses.boss_pos[0] = Vec2::new(1000.0, 1000.0);
        world.bosses.boss_health[0].current = 500.0;
        world.bosses.boss_inventory[0].weapons.clear();

        // Boss 2 рядом с Алтарём и слабым мобом: наносит урон FireAura (очередь урона) и SoulFeast
        world.add_coop_boss(2, Vec2::new(5000.0, 5000.0), "Boss2".to_string(), 0);
        world.bosses.boss_health[1].current = 500.0;
        world.bosses.boss_inventory[1].weapons = vec![
            WeaponSlot {
                kind: WeaponType::FireAura,
                level: 1,
                cooldown_timer: 0.0,
                base_cooldown: 1.0,
                damage: 50.0,
                is_evolved: false,
                limit_break_level: 0,
                bonus_projectiles: 0,
            },
            WeaponSlot {
                kind: WeaponType::SoulFeast,
                level: 1,
                cooldown_timer: 99.0,
                base_cooldown: 1.0,
                damage: 100.0,
                is_evolved: true,
                limit_break_level: 0,
                bonus_projectiles: 0,
            },
        ];

        crate::content::structures::spawn_blood_altar(&mut world, Vec2::new(5080.0, 5000.0));
        let altar_id = world.structures.id[0];

        let mob_id = world.alloc_id();
        let mut mob = MobEntity::new_test(mob_id, Vec2::new(5050.0, 5000.0), 1);
        mob.health = Health::new(10.0);
        mob.resistances = Default::default();
        world.mobs.push(mob);
        world.rebuild_spatial_grid();

        update_all_boss_effects(&mut world, 0.05);
        update_all_boss_combat(&mut world, 0.05);

        let contributors = world
            .structure_contributors
            .get(&altar_id)
            .expect("Altar contribution must be recorded");
        assert!(contributors.contains(&2), "Co-op Boss 2 must be recorded as contributor");
        assert!(!contributors.contains(&1), "Idle Boss 1 must NOT steal Boss 2's structure contribution");
        assert!(
            (world.bosses.boss_health[0].current - 500.0).abs() < 1e-3,
            "Idle Boss 1 must NOT gain Boss 2's SoulFeast kill heal, got {}",
            world.bosses.boss_health[0].current
        );
        assert!(
            (world.bosses.boss_health[1].current - 503.5).abs() < 1e-3,
            "Boss 2 must receive its own SoulFeast +3.5 HP on kill, got {}",
            world.bosses.boss_health[1].current
        );
    }

    #[test]
    fn test_20hz_fast_projectile_no_tunneling_and_status_burn_on_death() {
        use crate::ecs::components::combat::DamageType;
        use crate::ecs::components::inventory::{WeaponSlot, WeaponType};
        use crate::ecs::world::ProjectileEntity;

        let mut world = World::new();
        world.is_headless = true;
        world.bosses.boss_pos[0] = Vec2::new(1000.0, 1000.0);
        world.bosses.boss_inventory[0].weapons = vec![WeaponSlot {
            kind: WeaponType::NetherBlaze,
            level: 1,
            cooldown_timer: 99.0,
            base_cooldown: 1.0,
            damage: 50.0,
            is_evolved: true,
            limit_break_level: 0,
            bonus_projectiles: 0,
        }];

        // 1. Быстрый снаряд (1000 px/s -> 50px за 1 тик 0.05с) с последним тиком жизни lifetime=0.05
        // пролетает через моба на полпути в (1025, 1000) при radius=8 + 12 = 20 (< 25 до конца и старта!)
        let proj_id = world.alloc_id();
        world.projectiles.push(ProjectileEntity {
            id: proj_id,
            pos: Vec2::new(1000.0, 1000.0),
            prev_pos: Vec2::new(1000.0, 1000.0),
            vel: Vec2::new(1000.0, 0.0),
            damage: 80.0,
            damage_type: DamageType::True,
            armor_penetration: 1.0,
            lifetime: 0.05,
            radius: 8.0,
            pierce: 1,
            faction: crate::ecs::components::combat::Faction::Boss,
            owner_boss_id: Some(1),
            source_weapon: Some(WeaponType::ArcaneScepter),
            homing_strength: 0.0,
        });

        let mob_tunnel_id = world.alloc_id();
        let mut mob_tunnel = MobEntity::new_test(mob_tunnel_id, Vec2::new(1025.0, 1000.0), 1);
        mob_tunnel.health = Health::new(200.0);
        mob_tunnel.speed = 0.0;
        world.mobs.push(mob_tunnel);

        // 2. Моб умирает от горения в тот же тик (dt=0.05), когда burn_timer обнуляется с 0.05 до 0.0.
        // NetherBlaze все равно обязан взорвать труп и задеть соседа в пределах 55px.
        let burning_id = world.alloc_id();
        let mut burning_mob = MobEntity::new_test(burning_id, Vec2::new(3000.0, 3000.0), 1);
        burning_mob.health = Health::new(5.0);
        burning_mob.status.apply_burn(0.05, 200.0); // 200 * 0.05 = 10 dmg > 5 HP
        burning_mob.last_hit_boss_id = Some(1);
        burning_mob.speed = 0.0;
        world.mobs.push(burning_mob);

        let bystander_id = world.alloc_id();
        let mut bystander = MobEntity::new_test(bystander_id, Vec2::new(3030.0, 3000.0), 1);
        bystander.health = Health::new(100.0);
        bystander.speed = 0.0;
        world.mobs.push(bystander);

        world.rebuild_spatial_grid();
        crate::ecs::systems::movement::update_movement(&mut world, 0.05);
        update_all_boss_combat(&mut world, 0.05);

        let tunneled = world.mobs.iter().find(|m| m.id == mob_tunnel_id).expect("Mob A alive");
        assert!(
            (tunneled.health.current - 120.0).abs() < 1e-3,
            "Fast projectile at 20Hz must sweep segment and hit mob instead of tunneling/expiring: HP={}",
            tunneled.health.current
        );

        let neighbor = world.mobs.iter().find(|m| m.id == bystander_id).expect("Bystander alive");
        assert!(
            neighbor.health.current < 100.0,
            "NetherBlaze corpse explosion must still trigger when burn kills mob on its final 20Hz tick: HP={}",
            neighbor.health.current
        );
    }

    #[test]
    fn test_20hz_freeze_duration_dash_clear_and_coop_timers_no_double_tick() {
        use crate::ecs::components::combat::{DamageType, Faction};
        use crate::ecs::world::ProjectileEntity;

        let mut world = World::new();
        world.is_headless = true;
        world.bosses.boss_pos[0] = Vec2::new(500.0, 500.0);
        world.bosses.boss_facing[0] = Vec2::X;

        // 1. Freeze (0.15s = ровно 3 тика по 0.05s) должен замораживать моба на 3 тика и отпускать на 4-й
        let mob_id = world.alloc_id();
        let mut mob = MobEntity::new_test(mob_id, Vec2::new(2000.0, 2000.0), 1);
        mob.speed = 100.0;
        mob.status.apply_freeze(0.15);
        let initial_mob_pos = mob.pos;
        world.mobs.push(mob);

        // 2. Co-op AI Boss 2: единичный шаг update_boss_ai (runtime путь без повторного tick_coop_boss_timers)
        world.add_coop_boss(2, Vec2::new(3000.0, 3000.0), "Bot2".to_string(), 0);
        world.bosses.boss_dash_cooldown[1] = 1.0;
        world.bosses.boss_invulnerable_timer[1] = 0.25;

        // 3. Рывок Primary Boss очищает вражеский снаряд, чтобы тот не нанес swept-урон на том же тике
        let proj_id = world.alloc_id();
        world.projectiles.push(ProjectileEntity {
            id: proj_id,
            pos: Vec2::new(680.0, 500.0),
            prev_pos: Vec2::new(660.0, 500.0),
            vel: Vec2::new(400.0, 0.0),
            damage: 50.0,
            damage_type: DamageType::Physical,
            armor_penetration: 0.0,
            lifetime: 1.0,
            radius: 8.0,
            pierce: 1,
            faction: Faction::Director,
            owner_boss_id: None,
            source_weapon: None,
            homing_strength: 0.0,
        });
        crate::ecs::systems::boss_ai::resolve_boss_dash(&mut world, 0, Vec2::X);
        assert!(world.projectiles.lifetime[0] <= 0.0 && world.projectiles.pierce[0] == 0);
        world.bosses.boss_invulnerable_timer[0] = 0.0; // снимаем i-frames, чтобы проверить очистку именно самого снаряда
        let hp_before = world.bosses.boss_health[0].current;

        for tick in 0..4 {
            if tick == 0 {
                crate::ecs::systems::boss_ai::update_boss_ai(&mut world, 1, 0.05);
            }
            crate::ecs::systems::movement::update_movement(&mut world, 0.05);
            update_all_boss_combat(&mut world, 0.05);

            let mob_now = world.mobs.iter().find(|m| m.id == mob_id).unwrap();
            if tick < 3 {
                assert_eq!(
                    mob_now.pos, initial_mob_pos,
                    "Freeze 0.15s at 20Hz must keep mob stationary through tick {}",
                    tick + 1
                );
            } else {
                assert_ne!(
                    mob_now.pos, initial_mob_pos,
                    "Mob must resume moving on tick 4 after 0.15s freeze expires"
                );
            }
        }

        assert!(
            (world.bosses.boss_health[0].current - hp_before).abs() < 1e-4,
            "Director projectile cleared by dash must not hit on that tick"
        );
        assert!(
            (world.bosses.boss_dash_cooldown[1] - 0.95).abs() < 1e-4,
            "AI co-op dash cooldown must tick once by 0.05s (got {})",
            world.bosses.boss_dash_cooldown[1]
        );
        assert!(
            (world.bosses.boss_invulnerable_timer[1] - 0.20).abs() < 1e-4,
            "AI co-op invulnerability must tick once by 0.05s (got {})",
            world.bosses.boss_invulnerable_timer[1]
        );
    }
}
