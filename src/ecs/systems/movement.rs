use glam::Vec2;
use crate::presentation::*;
use crate::ecs::mobs::MotionRow;
#[cfg(feature = "allocation-profile")]
use crate::audit_timing::{Section, scope};
use crate::ecs::components::combat::{DamagePacket, DamageType, Faction};
use crate::ecs::components::inventory::{PassiveType, WeaponType};
use crate::ecs::world::{MAX_BOSSES, PRIMARY_BOSS_ID, PlayerId, World};

#[cfg(feature = "allocation-profile")]
std::thread_local! {
    static AUDIT_MOB_PARALLEL: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Lets a benchmark switch only the mob loop in the same interactive simulation.
#[cfg(feature = "allocation-profile")]
pub fn with_mob_parallel<T>(parallel: bool, run: impl FnOnce() -> T) -> T {
    struct Restore(Option<bool>);
    impl Drop for Restore {
        fn drop(&mut self) {
            AUDIT_MOB_PARALLEL.set(self.0);
        }
    }

    let _restore = Restore(AUDIT_MOB_PARALLEL.replace(Some(parallel)));
    run()
}

#[inline(always)]
fn tick_status_timer(timer: &mut f32, dt: f32) {
    *timer -= dt;
    if *timer <= 1e-4 {
        *timer = 0.0;
    }
}

#[derive(Clone, Copy, Default)]
struct LiveBoss {
    id: PlayerId,
    pos: Vec2,
    vel: Vec2,
}

#[inline(always)]
fn mob_target_pos(
    target_boss_id: Option<PlayerId>,
    pos: Vec2,
    primary_boss_pos: Vec2,
    primary_boss_alive: bool,
    live_coop_bosses: &[LiveBoss],
) -> Vec2 {
    if let Some(id) = target_boss_id {
        if id == PRIMARY_BOSS_ID && primary_boss_alive {
            return primary_boss_pos;
        }
        if let Some(player) = live_coop_bosses.iter().find(|player| player.id == id) {
            return player.pos;
        }
    }

    let mut nearest = primary_boss_alive
        .then(|| (primary_boss_pos, primary_boss_pos.distance_squared(pos)));
    for player in live_coop_bosses {
        let distance = player.pos.distance_squared(pos);
        if nearest.is_none_or(|(_, best)| distance < best) {
            nearest = Some((player.pos, distance));
        }
    }
    nearest.map_or(primary_boss_pos, |(pos, _)| pos)
}

#[inline(always)]
fn update_single_mob(
    mob_idx: usize,
    mob: MotionRow<'_>,
    primary_boss_pos: Vec2,
    primary_boss_alive: bool,
    live_coop_bosses: &[LiveBoss],
    crowd_grid: &crate::core::crowd::CrowdDensityGrid,
    prev_positions: &[Vec2],
    spatial_grid: &crate::core::spatial_grid::SpatialGrid,
    dt: f32,
) {
    // Обновление таймеров статусов: вычисляем замедление/заморозку на текущий тик ДО декремента
    // и обнуляем суб-эпсилонный float-остаток, чтобы длительность N * 0.05с работала ровно N тиков.
    mob.status.tick_damage(mob.health, mob.resistances, mob.last_hit_boss_id, dt);
    let speed_mult = mob.status.get_speed_multiplier();
    if mob.status.slow_timer > 0.0 {
        tick_status_timer(&mut mob.status.slow_timer, dt);
    }
    if mob.status.freeze_timer > 0.0 {
        tick_status_timer(&mut mob.status.freeze_timer, dt);
    }

    // Кулдаун атаки уменьшается непрерывно, в том числе во время движения к боссу
    if *mob.attack_timer > 0.0 {
        *mob.attack_timer = (*mob.attack_timer - dt).max(0.0);
    }

    // Сначала назначенный живой Босс, затем ближайший живой в порядке слотов.
    let target_pos = mob_target_pos(mob.target_boss_id, *mob.pos, primary_boss_pos, primary_boss_alive, live_coop_bosses);

    use crate::content::mobs::{cast_range, contact_reach, ECHO_SPEED, ECHO_LIFETIME};
    // A void echo casts independently of the six squads. Its shot has no
    // explicit range gate, but chasing past its full travel distance is futile.
    let ranged = if mob.echo { Some(ECHO_SPEED * ECHO_LIFETIME) } else { cast_range(mob.tier) };
    let reach = ranged.unwrap_or_else(|| contact_reach(mob.tier, mob.radius));
    let delta = target_pos - *mob.pos;
    let dist_sq = delta.length_squared();
    let step = (mob.speed * speed_mult * dt).max(0.);
    // A sub-unit inset prevents a float-rounding stall at a strict '<' check.
    let stop = reach - 0.5;
    *mob.vel = Vec2::ZERO;
    if step > 0. && mob.health.is_alive() && (primary_boss_alive || !live_coop_bosses.is_empty()) {
        if dist_sq >= reach * reach {
            let start = *mob.pos;
            let d = dist_sq.sqrt();
            let axis = delta / d;
            let steering = crowd_grid.compute_steering(start, axis, mob.speed * speed_mult);
            *mob.pos += steering * dt;
            crate::core::crowd::CrowdDensityGrid::micro_separate_same_cell(
                mob_idx, mob.pos, prev_positions, spatial_grid, mob.radius * 1.8,
            );
            // Neither the final walk step nor separation may tunnel through
            // the ring, even for a fast runner or large simulation delta.
            let inward = (*mob.pos - start).dot(axis);
            if inward > d - stop {
                *mob.pos -= axis * (inward - (d - stop));
            }
            *mob.vel = (*mob.pos - start) / dt;
        } else if ranged.is_none() && dist_sq < (stop - 0.5).powi(2) && !matches!(mob.tier, 5 | 13) {
            // The player can walk into the ring. Let the attacker give ground
            // at its own walking speed; never push the player or teleport.
            let d = dist_sq.sqrt();
            let away = if d > 1e-4 { -delta / d } else {
                [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y][mob_idx & 3]
            };
            let offset = away * step.min(stop - d);
            *mob.pos += offset;
            *mob.vel = offset / dt;
        }
    }

    // Применение импульса отбрасывания (knockback), кроме иммунных големов
    if !mob.knockback_immune && mob.knockback_vel.length_squared() > 1.0 {
        *mob.pos += *mob.knockback_vel * dt;
        *mob.knockback_vel *= 0.88; // Плавное затухание импульса
    }

    // Ограничение координат мобов границами карты (защита от вылета за карту при отталкивании)
    let margin = 20.0;
    mob.pos.x = mob.pos.x.clamp(margin, crate::core::MAP_WIDTH - margin);
    mob.pos.y = mob.pos.y.clamp(margin, crate::core::MAP_HEIGHT - margin);
}

pub fn update_movement(world: &mut World, dt: f32) {
    update_movement_with_presentation(&mut NoPresentation, world, dt)
}

pub fn update_movement_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, dt: f32) {
    #[cfg(feature = "allocation-profile")]
    let _movement_timing = crate::audit_timing::scope(crate::audit_timing::Section::Movement);
    let boss_pos = world.bosses.boss_pos[0];
    let boss_vel = world.bosses.boss_vel[0];
    let primary_boss_alive = world.bosses.boss_health[0].is_alive();
    let mut live_coop_bosses = [LiveBoss::default(); MAX_BOSSES - 1];
    let mut live_coop_count = 0;
    for player in world.bosses.others().filter(|player| player.boss_health.is_alive()) {
        live_coop_bosses[live_coop_count] = LiveBoss { id: player.id, pos: player.boss_pos, vel: player.boss_vel };
        live_coop_count += 1;
    }
    let live_coop_bosses = &live_coop_bosses[..live_coop_count];

    // 1. Построение плоского массива позиций (SoA) и сетки плотностей Continuum Crowds
    world.scratch.prev_mob_positions.clear();
    world.scratch.prev_mob_positions.extend_from_slice(world.mobs.visible().positions());
    world.crowd_grid.clear();
    world.crowd_grid.splat_positions(&world.scratch.prev_mob_positions);
    world.crowd_grid.compute_blurred_gradients();

    // 2. Построение SpatialGrid по текущим координатам для мгновенного микро-отталкивания
    {
        #[cfg(feature = "allocation-profile")]
        let _timing = scope(Section::SpatialBeforeMovement);
        world.spatial_grid.rebuild_from_positions(&world.scratch.prev_mob_positions);
    }

    // 3. Обновление движения, физики и эффектов мобов:
    // В Headless (обучение): последовательный цикл внутри своего потока Rayon (0 оверхеда).
    // В игре с графикой: параллельное обновление на всех потоках для максимального FPS.
    let is_headless = world.is_headless;
    #[cfg(feature = "allocation-profile")]
    let is_headless = AUDIT_MOB_PARALLEL.get().map_or(is_headless, |parallel| !parallel);
    let crowd_grid = &world.crowd_grid;
    let prev_positions = &world.scratch.prev_mob_positions;
    let spatial_grid = &world.spatial_grid;

    #[cfg(feature = "allocation-profile")]
    let mob_timing = crate::audit_timing::scope(crate::audit_timing::Section::MobLoop);
    world.mobs.for_each_motion(!is_headless, |idx, mob| {
        update_single_mob(
            idx, mob, boss_pos, primary_boss_alive, live_coop_bosses,
            crowd_grid, prev_positions, spatial_grid, dt,
        );
    });

    #[cfg(feature = "allocation-profile")]
    drop(mob_timing);

    // 4. Перестроение Пространственной Сетки (Spatial Grid) для мгновенных запросов снарядов O(1)
    {
        #[cfg(feature = "allocation-profile")]
        let _timing = scope(Section::SpatialAfterMovement);
        world.rebuild_spatial_grid();
    }

    // 5. Обновление снарядов (включая активное самонаведение в полете)
    let primary_id = world.bosses.id[0];
    let mut owner_states = [(0, Vec2::ZERO, false); MAX_BOSSES];
    for (state, boss) in owner_states.iter_mut().zip(world.bosses.iter()) {
        *state = (boss.id, boss.boss_pos, boss.boss_inventory.has_passive(PassiveType::DivinityAura));
    }
    let boss_owner_states = &owner_states[..world.bosses.len()];
    let primary_has_divinity = boss_owner_states[0].2;

    let homing_buf = &mut world.scratch.homing_mobs;
    let divinity_buf = &mut world.scratch.divinity_mobs;
    let shots = &mut world.projectiles;
    for slot in 0..shots.len() {
        let lifetime = shots.lifetime[slot];
        if lifetime <= 0.0 || shots.pierce[slot] == 0 {
            continue;
        }
        let pos = shots.pos[slot];
        let faction = shots.faction[slot];
        let homing_strength = shots.homing_strength[slot];
        let mut vel = shots.vel[slot];
        if homing_strength > 0.0 {
            #[cfg(feature = "allocation-profile")]
            let _timing = scope(Section::Homing);
            let search_radius = 450.0f32;
            let mut closest_target_pos = None;
            let mut closest_target_vel = Vec2::ZERO;
            let mut min_dist_sq = search_radius * search_radius;

            if faction == Faction::Boss {
                // Ищем ближайшего живого моба через Spatial Grid без аллокаций
                world.spatial_grid.query_nearby_into(pos, search_radius, homing_buf);
                let mobs = world.mobs.visible();
                let positions = mobs.positions();
                let health = mobs.health();
                let velocities = mobs.velocities();
                for &idx in homing_buf.iter() {
                    if let Some(&target_pos) = positions.get(idx)
                        && health[idx].is_alive()
                    {
                        let dist_sq = target_pos.distance_squared(pos);
                        if dist_sq < min_dist_sq {
                            min_dist_sq = dist_sq;
                            closest_target_pos = Some(target_pos);
                            closest_target_vel = velocities[idx];
                        }
                    }
                }
                // Если мобов в радиусе нет — проверяем живые алтари
                if closest_target_pos.is_none() {
                    let structures = &world.structures;
                    for (slot, health) in structures.health.iter().enumerate() {
                        if health.is_alive() {
                            let target_pos = structures.pos[slot];
                            let dist_sq = target_pos.distance_squared(pos);
                            if dist_sq < min_dist_sq {
                                min_dist_sq = dist_sq;
                                closest_target_pos = Some(target_pos);
                                closest_target_vel = Vec2::ZERO;
                            }
                        }
                    }
                }
            } else if faction == Faction::Director {
                if primary_boss_alive {
                    closest_target_pos = Some(boss_pos);
                    closest_target_vel = boss_vel;
                    min_dist_sq = pos.distance_squared(boss_pos);
                }
                for player in live_coop_bosses {
                    let dist_sq = pos.distance_squared(player.pos);
                    if dist_sq < min_dist_sq {
                        min_dist_sq = dist_sq;
                        closest_target_pos = Some(player.pos);
                        closest_target_vel = player.vel;
                    }
                }
            }

            if let Some(target_pos) = closest_target_pos {
                vel = crate::core::math::calculate_proportional_navigation_vel(
                    pos,
                    vel,
                    target_pos,
                    closest_target_vel,
                    homing_strength,
                    dt,
                );
            }
        }

        // Механика бумеранга (FaithBoomerang и HeavenlyJudgment):
        // После первой фазы полета плавно возвращается к выпустившему его боссу
        let owner_id = shots.owner_boss_id[slot];
        // Keep the bounded roster lookup lazy: plain unaffiliated movement
        // does not use the owner's position or passive.
        let owner_state = || {
            let id = owner_id.unwrap_or(primary_id);
            boss_owner_states.iter().find(|&&(bid, _, _)| bid == id)
        };
        if let Some(src) = shots.source_weapon[slot] {
            let remaining_after_step = lifetime - dt;
            if (src == WeaponType::FaithBoomerang && remaining_after_step < 0.65)
                || (src == WeaponType::HeavenlyJudgment && remaining_after_step < 0.70)
            {
                let return_pos = owner_state().map_or(boss_pos, |&(_, pos, _)| pos);
                let to_boss = (return_pos - pos).normalize_or_zero();
                let current_spd = vel.length().max(280.0);
                vel = vel.lerp(to_boss * current_spd, (5.0 * dt).min(1.0));
            }

            // Механика рикошета от стен арены (RunicPrism и SpatialShatter)
            if src == WeaponType::RunicPrism || src == WeaponType::SpatialShatter {
                let map_w = crate::core::MAP_WIDTH;
                let map_h = crate::core::MAP_HEIGHT;
                if (pos.x <= 25.0 && vel.x < 0.0) || (pos.x >= map_w - 25.0 && vel.x > 0.0) {
                    vel.x = -vel.x;
                }
                if (pos.y <= 25.0 && vel.y < 0.0) || (pos.y >= map_h - 25.0 && vel.y > 0.0) {
                    vel.y = -vel.y;
                }
            }
        }

        // Аура Божественности (DivinityAura): святой урон вокруг летящих снарядов владельца
        if faction == Faction::Boss
            && owner_id.map_or(primary_has_divinity, |_| owner_state().is_some_and(|&(_, _, has)| has))
        {
            let aura_rad = 52.0;
            world.spatial_grid.query_nearby_into(pos, aura_rad, divinity_buf);
            let aura_rad_sq = aura_rad * aura_rad;
            for &idx in divinity_buf.iter() {
                let visible = world.mobs.visible();
                if visible.positions().get(idx).is_some_and(|point| point.distance_squared(pos) < aura_rad_sq)
                    && visible.health()[idx].is_alive()
                {
                    let mob = world.mobs.row_mut(idx);
                    mob.health.take_attributed_damage(35.0 * dt, mob.last_hit_boss_id, owner_id);
                }
            }
        }

        shots.prev_pos[slot] = pos;
        shots.pos[slot] = pos + vel * dt.min(lifetime);
        shots.vel[slot] = vel;
    }

    // Обновление таймеров электрических дуг молний
    world.lightning_arcs.retain_mut(|(_, _, timer)| {
        *timer -= dt;
        *timer > 0.0
    });

    // 4. Обновление кислотных луж Босса (Чумные Сферы и Токсичный Мор)
    let pools = &mut world.acid_pools;
    for slot in 0..pools.len() {
        pools.lifetime[slot] -= dt;
        if pools.is_director_source[slot] {
            continue;
        }

        // Лужи Босса наносят урон МОБАМ (Босса они не трогают)
        // Player acid applies its last tick before compaction.
        let pos = pools.pos[slot];
        let radius = pools.radius[slot];
        let radius_sq = radius * radius;
        world.spatial_grid.query_nearby_into(pos, radius, homing_buf);
        for &idx in homing_buf.iter() {
            if world.mobs.visible().positions().get(idx).is_some_and(|point| point.distance_squared(pos) < radius_sq) {
                let mob = world.mobs.row_mut(idx);
                if !mob.resistances.is_immune_to(DamageType::Poison) {
                    mob.status.apply_poison_from(2.5, pools.dps[slot] * 0.5, pools.owner_boss_id[slot]);
                }
                if pools.corrosive[slot] {
                    // Разъедает плоскую броню
                    mob.resistances.flat_armor = (mob.resistances.flat_armor - dt * 2.0).max(0.0);
                }
                world.damage_queue.push(DamagePacket::mob(
                    Some(0),
                    idx,
                    mob.id,
                    pools.dps[slot] * dt,
                    DamageType::Poison,
                    0.5,
                ).with_owner(pools.owner_boss_id[slot]));
            }
        }
    }
    pools.retain_by(|pools, slot| pools.lifetime[slot] > 0.0);

    // 4.1 Чумные Споры Директора: периодический урон отравления (Poison DoT по Боссу)
    if world.bosses.boss_poison_timer[0] > 0.0 {
        world.bosses.boss_poison_timer[0] = (world.bosses.boss_poison_timer[0] - dt).max(0.0);
        let dps = world.bosses.boss_poison_dps[0];
        world.total_damage_dealt_to_boss += world.bosses.row_mut(0).apply_poison_hazard(dps, dt);

        if world.bosses.boss_poison_timer[0] <= 0.0 {
            world.bosses.boss_poison_dps[0] = 0.0;
        }

        presentation.cue(Cue::Miasma { pos: world.bosses.boss_pos[0] });
    } else {
        world.bosses.boss_poison_dps[0] = 0.0;
    }

    // 4.2 Чумные Споры Директора: защитные миазмы вокруг Алтарей Крови
    let pestilence_lvl = world.directors.first().map_or(0, |d| d.grade_pestilence);
    if pestilence_lvl > 0 {
        let miasma_radius = 160.0f32;
        let miasma_dps = 10.0 + (pestilence_lvl as f32) * 2.5;
        let structures = &world.structures;
        let boss_pos = world.bosses.boss_pos[0];
        let in_miasma = structures.structure_type.iter().enumerate().any(|(slot, &kind)| {
            crate::content::structures::is_altar_structure_type(kind)
                && boss_pos.distance_squared(structures.pos[slot]) < miasma_radius * miasma_radius
        });
        if in_miasma {
            world.total_damage_dealt_to_boss += world.bosses.row_mut(0).apply_poison_hazard(miasma_dps, dt);
        }
    }

    // 4.3 Физическая коллизия Босса со Стенами-Баррикадами
    let structures = &world.structures;
    for slot in super::arena::living_wall_slots(structures) {
        if let Some((pos, normal)) = super::arena::separate(world.bosses.boss_pos[0], structures.pos[slot], structures.radius[slot]) {
            world.bosses.boss_pos[0] = pos;

            // Скольжение вдоль стены: устраняем составляющую скорости, направленную внутрь баррикады
            let normal_vel = world.bosses.boss_vel[0].dot(normal);
            if normal_vel < 0.0 {
                world.bosses.boss_vel[0] -= normal * normal_vel;
            }
        }
    }

    // 5. Магнетизм кристаллов душ ко всем живым боссам (с учетом их MagnetSphere)
    let mut magnet_bosses = [(Vec2::ZERO, 0.0, false); MAX_BOSSES];
    let mut magnet_count = 0;
    for (slot, player) in world.bosses.iter().enumerate() {
        // The primary's magnetism uses the same pre-hazard position and alive state as its projectiles.
        let (pos, alive) = if slot == 0 { (boss_pos, primary_boss_alive) } else { (player.boss_pos, player.boss_health.is_alive()) };
        if !alive { continue; }
        let r = player.boss_inventory.get_effective_magnet_radius();
        let r_sq = r * r;
        let picked_magnet = world
            .gems
            .is_magnet
            .iter()
            .zip(world.gems.pos.iter())
            .any(|(&is_magnet, gem_pos)| is_magnet && gem_pos.distance_squared(pos) < r_sq);
        magnet_bosses[magnet_count] = (pos, r_sq, picked_magnet);
        magnet_count += 1;
    }

    let magnet_bosses = &magnet_bosses[..magnet_count];
    if !magnet_bosses.is_empty() {
        let any_magnet_active = magnet_bosses.iter().any(|&(_, _, m)| m);
        for gem_pos in world.gems.pos.iter_mut() {
            let mut best_target: Option<(Vec2, f32, bool)> = None;
            for &(b_pos, r_sq, b_magnet) in magnet_bosses {
                if any_magnet_active && !b_magnet {
                    continue;
                }
                let dist_sq = b_pos.distance_squared(*gem_pos);
                if (any_magnet_active || dist_sq < r_sq)
                    && dist_sq > 1.0
                    && best_target.map_or(true, |(_, best_sq, _)| dist_sq < best_sq)
                {
                    best_target = Some((b_pos, dist_sq, any_magnet_active));
                }
            }
            if let Some((target_pos, dist_sq, is_global_magnet)) = best_target {
                let dist = dist_sq.sqrt().max(1.0);
                let dir = (target_pos - *gem_pos) / dist;
                let pull_speed = if is_global_magnet { 550.0 } else { 280.0 };
                *gem_pos += dir * (pull_speed * dt);
            }
        }
    }

    if presentation.enabled() {
        presentation.emit(PresentationEvent::Age(dt));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::world::MobEntity;

    #[test]
    fn homing_tests_distance_from_the_projectile_and_retains_grid_order_on_ties() {
        use crate::core::math::calculate_proportional_navigation_vel;
        use crate::core::spatial_grid::{SpatialGrid, SpatialGridBackend};
        use crate::ecs::world::ProjectileEntity;
        let origin = Vec2::new(3000.0, 3000.0);
        let near = origin + Vec2::new(70.0, 60.0);
        let far = origin + Vec2::new(210.0, -150.0);
        let tie = origin + Vec2::new(70.0, -60.0);
        let old_velocity = Vec2::X * 100.0;
        let strength = 4.0;
        let dt = 0.05;
        for backend in [SpatialGridBackend::DenseLinked, SpatialGridBackend::DenseCsr] {
            for equal in [false, true] {
                let mut world = World::seeded(151, true);
                world.spatial_grid = SpatialGrid::new_with_backend(crate::core::MAP_WIDTH, crate::core::MAP_HEIGHT, backend);
                let first_target = if equal { tie } else { far };
                for (id, pos, dead) in [
                    (10, first_target, false),
                    (15, origin + Vec2::new(8.0, 8.0), true),
                    (20, near, false)
                ] {
                    let mut m = MobEntity::new_test(id, pos, 1);
                    m.speed = 0.0;
                    if dead { m.health.current = 0.0; }
                    world.mobs.push(m);
                }
                world.rebuild_spatial_grid();
                let mut order = Vec::new();
                world.spatial_grid.query_nearby_into(origin, 450.0, &mut order);
                let order: Vec<_> = order.into_iter().filter(|&i| world.mobs.row(i).health.is_alive()).collect();
                assert_eq!(order.len(), 2);
                if !equal { assert_eq!(order[0], 0, "far target must precede the near one in the fixture"); }
                let target = if equal { world.mobs.row(order[0]).pos } else { near };
                let expected = calculate_proportional_navigation_vel(origin, old_velocity, target, Vec2::ZERO, strength, dt);
                let other = if target == near { first_target } else { near };
                assert_ne!(expected, calculate_proportional_navigation_vel(origin, old_velocity, other, Vec2::ZERO, strength, dt));
                world.projectiles.push(ProjectileEntity {
                    id: 70, pos: origin, prev_pos: origin, vel: old_velocity,
                    damage: 1.0, damage_type: DamageType::Physical, armor_penetration: 0.0,
                    lifetime: 1.0, radius: 3.0, pierce: 1, faction: Faction::Boss,
                    owner_boss_id: Some(1), source_weapon: None, homing_strength: strength,
                });
                let rng = world.simulation_rng_preview();
                update_movement(&mut world, dt);
                assert_eq!(world.projectiles.prev_pos[0], origin);
                assert_eq!(world.projectiles.vel[0], expected);
                assert_eq!(world.projectiles.pos[0], origin + expected * dt);
                assert_eq!(world.simulation_rng_preview(), rng);
            }
        }
    }

    #[test]
    fn acid_final_tick_queues_boss_pools_in_order_and_compacts_afterwards() {
        use crate::ecs::components::combat::DamageTarget;
        use crate::ecs::world::AcidPoolEntity;
        let mut world = World::seeded(73, true);
        let center = Vec2::new(1000.0, 1000.0);
        for (id, dx) in [(80, 0.0), (82, 40.0)] {
            let mut mob = MobEntity::new_test(id, center + Vec2::X * dx, 1);
            mob.speed = 0.0;
            mob.resistances.flat_armor = 5.0;
            world.mobs.push(mob);
        }
        for (id, director, dps, owner, lifetime) in [
            (90, false, 20.0, Some(7), 0.02),
            (10, true, 999.0, None, 1.0),
            (50, false, 36.0, Some(1), 1.0),
        ] {
            world.acid_pools.push(AcidPoolEntity {
                id, pos: center, radius: 40.0, lifetime, dps, corrosive: id == 90,
                is_director_source: director, owner_boss_id: owner,
            });
        }
        let dt = 0.05;
        // AcidPoolTable assigns its own monotonic IDs on insertion.
        let survivor_ids = [world.acid_pools.id[1], world.acid_pools.id[2]];
        let rng = world.simulation_rng_preview();
        update_movement(&mut world, dt);
        assert_eq!(&*world.acid_pools.id, &survivor_ids);
        assert_eq!(world.damage_queue.len(), 2);
        for (packet, (owner, dps)) in world.damage_queue.iter().zip([(7, 20.0), (1, 36.0)]) {
            assert!(matches!(packet.target, DamageTarget::Mob { index: 0, id: 80 }));
            assert_eq!(packet.owner_boss_id, Some(owner));
            assert_eq!(packet.amount, dps * dt);
        }
        assert_eq!(world.mobs.row(0).resistances.flat_armor, 5.0 - dt * 2.0);
        assert_eq!(world.mobs.row(1).resistances.flat_armor, 5.0);
        assert_eq!(world.simulation_rng_preview(), rng);
    }

    #[test]
    fn mob_steering_prioritizes_assigned_boss_then_live_roster_order() {
        let primary_pos = Vec2::X;
        let live_coop = [
            LiveBoss { id: 5, pos: Vec2::Y, vel: Vec2::ZERO },
            LiveBoss { id: 2, pos: Vec2::NEG_X, vel: Vec2::ZERO },
        ];
        let mut mob = MobEntity::new_test(20, Vec2::ZERO, 1);
        assert_eq!(mob_target_pos(mob.target_boss_id, mob.pos, primary_pos, true, &live_coop), primary_pos);
        assert_eq!(mob_target_pos(mob.target_boss_id, mob.pos, primary_pos, false, &live_coop), Vec2::Y);

        mob.target_boss_id = Some(2);
        assert_eq!(mob_target_pos(mob.target_boss_id, mob.pos, primary_pos, true, &live_coop), Vec2::NEG_X);
        mob.target_boss_id = Some(3);
        assert_eq!(mob_target_pos(mob.target_boss_id, mob.pos, primary_pos, false, &live_coop), Vec2::Y);
        assert_eq!(mob_target_pos(mob.target_boss_id, mob.pos, primary_pos, false, &[]), primary_pos);
    }
}

#[cfg(test)]
mod reach_checks {
    use super::*;
    use crate::content::mobs::{cast_range, contact_reach, get_mob_base_stats};
    use crate::ecs::{systems::{combat::update_combat, skills::update_enemy_mob_attacks}, world::MobEntity};

    const DT: f32 = 0.05;
    fn setup(tier: u8, d: f32) -> World {
        let mut w = World::seeded(337, true);
        w.bosses.boss_inventory[0].astral_cloak_charges = 0;
        let s = get_mob_base_stats(tier);
        let mut m = MobEntity::new_test(881, w.bosses.boss_pos[0] + Vec2::X * d, tier);
        m.speed = s.base_spd;
        m.damage = s.base_dmg;
        m.radius = s.base_rad;
        m.is_hero = tier >= 17;
        w.mobs.push(m);
        w
    }
    fn dist(w: &World) -> f32 {
        w.bosses.boss_pos[0].distance(w.mobs.row(0).pos)
    }

    #[test]
    fn every_caster_holds_during_cooldown_fires_and_follows_departure() {
        for t in [3, 7, 8, 11, 15, 16] {
            let r = cast_range(t).unwrap();
            let mut w = setup(t, r);
            update_enemy_mob_attacks(&mut w, DT);
            assert!(w.projectiles.is_empty());
            update_movement(&mut w, DT);
            let at = w.mobs.row(0).pos;
            assert!((r - 1.0..r).contains(&dist(&w)));
            for _ in 0..63 {
                update_enemy_mob_attacks(&mut w, DT);
                update_movement(&mut w, DT);
                assert_eq!(at,w.mobs.row(0).pos);
                assert_eq!(Vec2::ZERO,w.mobs.row(0).vel);
            }
            assert!(w.projectiles.len() >= 2, "T{t}");
            w.bosses.boss_pos[0].x -= 75.;
            let before = dist(&w);
            update_movement(&mut w, DT);
            assert!(dist(&w)<before);
            for _ in 0..25 { update_movement(&mut w, DT); }
            assert!((r - 1.0..r).contains(&dist(&w)));
            eprintln!("caster T{t}: {:.1}/{r} shots={}",dist(&w),w.projectiles.len());
        }
    }

    #[test]
    fn contact_damage_from_ring_without_crossing_target() {
        for t in [1,2,4,6,9,10,12,14,17,18] {
            let mut w = setup(t,145.);
            let r = w.mobs.row(0).radius;
            let nearest = contact_reach(t,r);
            for _ in 0..54 {
                update_movement(&mut w,DT);
                assert!(dist(&w) > nearest-1.);
            }
            assert!(dist(&w)<nearest);
            let hp=w.bosses.boss_health[0].current;
            update_combat(&mut w,DT);
            assert!(w.bosses.boss_health[0].current<hp,"T{t}");
            eprintln!("melee T{t}: centers={:.2} edge={:.2} dHP={:.3}",dist(&w),dist(&w)-24.-r,hp-w.bosses.boss_health[0].current);
        }
    }

    #[test]
    fn fuse_clone_growth_freeze_and_no_dash_teleport() {
        let mut bomb=setup(5,41.);
        update_movement(&mut bomb,DT);
        assert!(dist(&bomb)<39.);
        update_combat(&mut bomb,DT);
        assert!(bomb.mobs.is_empty());
        assert!(bomb.bosses.boss_health[0].current<1200.);
        let mut echo=World::seeded(71,true);
        let mut clone=MobEntity::new_test(22,echo.bosses.boss_pos[0]+Vec2::X*578.,17);
        clone.owner_hero_id=Some(7);clone.radius=15.;
        echo.mobs.push(clone);
        for _ in 0..12 {update_movement(&mut echo,DT);}
        assert!((569.0..570.).contains(&dist(&echo)));
        let mut large=setup(18,197.);
        *large.mobs.row_mut(0).radius=160.;
        for _ in 0..4{update_movement(&mut large,DT);}
        update_combat(&mut large,DT);
        assert!(large.bosses.boss_health[0].current<1200.);
        let mut inside=setup(1,0.);
        inside.mobs.row_mut(0).status.freeze_timer=DT;
        update_movement(&mut inside,DT);
        assert_eq!(dist(&inside),0.);
        update_movement(&mut inside,DT);
        assert!(dist(&inside)>0. && dist(&inside)<=5.26);
        for _ in 0..15{update_movement(&mut inside,DT);}
        assert!((54.0..55.).contains(&dist(&inside)));
    }

    #[test]
    fn crowded_ring_does_not_cross_and_has_same_result_for_parallel_motion() {
        let arrange = || {
        let mut seq=setup(1,100.);
        let center=seq.bosses.boss_pos[0];
        for i in 1..256 {
            let tier=[1,2,3,4][i%4];
            let d=if tier==3 { 314.0 } else { 74.0 };
            let mut m=MobEntity::new_test(900+i,center+Vec2::from_angle(i as f32*2.401)*d,tier);
            m.radius=get_mob_base_stats(tier).base_rad;
            seq.mobs.push(m);
        }
        seq };
        let mut seq=arrange();let mut par=arrange();let center=seq.bosses.boss_pos[0];
        par.is_headless=false;
        for _ in 0..16 {
            update_movement(&mut seq, DT);
            update_movement(&mut par, DT);
            assert_eq!(seq.mobs.visible().positions(),par.mobs.visible().positions());
            for m in seq.mobs.visible().iter() {
                let stop=cast_range(m.tier).unwrap_or_else(||contact_reach(m.tier,m.radius));
                assert!(m.pos.distance(center)>stop-1.0,"T{}",m.tier);
            }
        }
        let ready=seq.mobs.visible().iter().filter(|m| m.pos.distance(center)<cast_range(m.tier).unwrap_or_else(||contact_reach(m.tier,m.radius))).count();
        eprintln!("crowd: {ready}/256 inside their attack envelope");
        assert!(ready>100);
    }
}
