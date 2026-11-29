use macroquad::prelude::*;
use rayon::prelude::*;
#[cfg(feature = "allocation-profile")]
use crate::bench::audit_timing::{Section, scope};
use crate::ecs::components::combat::{DamagePacket, DamageType, Faction};
use crate::ecs::components::inventory::{PassiveType, WeaponType};
use crate::ecs::world::{MAX_BOSSES, MobEntity, PRIMARY_BOSS_ID, PlayerId, World};

#[cfg(feature = "allocation-profile")]
std::thread_local! {
    static AUDIT_MOB_PARALLEL: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Lets a benchmark switch only the mob loop in the same interactive simulation.
#[cfg(feature = "allocation-profile")]
pub(crate) fn with_mob_parallel<T>(parallel: bool, run: impl FnOnce() -> T) -> T {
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
    mob: &MobEntity,
    primary_boss_pos: Vec2,
    primary_boss_alive: bool,
    live_coop_bosses: &[LiveBoss],
) -> Vec2 {
    if let Some(id) = mob.target_boss_id {
        if id == PRIMARY_BOSS_ID && primary_boss_alive {
            return primary_boss_pos;
        }
        if let Some(player) = live_coop_bosses.iter().find(|player| player.id == id) {
            return player.pos;
        }
    }

    let mut nearest = primary_boss_alive
        .then(|| (primary_boss_pos, primary_boss_pos.distance_squared(mob.pos)));
    for player in live_coop_bosses {
        let distance = player.pos.distance_squared(mob.pos);
        if nearest.is_none_or(|(_, best)| distance < best) {
            nearest = Some((player.pos, distance));
        }
    }
    nearest.map_or(primary_boss_pos, |(pos, _)| pos)
}

#[inline(always)]
fn update_single_mob(
    mob_idx: usize,
    mob: &mut MobEntity,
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
    mob.status.tick_damage(&mut mob.health, &mob.resistances, &mut mob.last_hit_boss_id, dt);
    let speed_mult = mob.status.get_speed_multiplier();
    if mob.status.slow_timer > 0.0 {
        tick_status_timer(&mut mob.status.slow_timer, dt);
    }
    if mob.status.freeze_timer > 0.0 {
        tick_status_timer(&mut mob.status.freeze_timer, dt);
    }

    // Кулдаун атаки уменьшается непрерывно, в том числе во время движения к боссу
    if mob.attack_timer > 0.0 {
        mob.attack_timer = (mob.attack_timer - dt).max(0.0);
    }

    // Сначала назначенный живой Босс, затем ближайший живой в порядке слотов.
    let target_pos = mob_target_pos(mob, primary_boss_pos, primary_boss_alive, live_coop_bosses);

    // Движение к цели с учетом замедления и заморозки
    let diff = target_pos - mob.pos;
    let dist = diff.length();

    if dist > 2.0 && speed_mult > 0.0 {
        let goal_dir = diff / dist;
        let speed = mob.speed * speed_mult;

        // Continuum Crowds: комбинируем вектор цели с градиентом давления толпы
        mob.vel = crowd_grid.compute_steering(mob.pos, goal_dir, speed);
        mob.pos += mob.vel * dt;

        // Микро-отталкивание для мобов в той же ячейке (проверяет не более 1-2 соседей)
        crate::core::crowd::CrowdDensityGrid::micro_separate_same_cell(
            mob_idx,
            &mut mob.pos,
            prev_positions,
            spatial_grid,
            mob.radius * 1.8,
        );
    } else {
        mob.vel = Vec2::ZERO;
    }

    // Применение импульса отбрасывания (knockback), кроме иммунных големов
    if !mob.knockback_immune && mob.knockback_vel.length_squared() > 1.0 {
        mob.pos += mob.knockback_vel * dt;
        mob.knockback_vel *= 0.88; // Плавное затухание импульса
    }

    // Ограничение координат мобов границами карты (защита от вылета за карту при отталкивании)
    let margin = 20.0;
    mob.pos.x = mob.pos.x.clamp(margin, crate::core::MAP_WIDTH - margin);
    mob.pos.y = mob.pos.y.clamp(margin, crate::core::MAP_HEIGHT - margin);
}

pub fn update_movement(world: &mut World, dt: f32) {
    #[cfg(feature = "allocation-profile")]
    let _movement_timing = crate::bench::audit_timing::scope(crate::bench::audit_timing::Section::Movement);
    let boss_pos = world.bosses[0].boss_pos;
    let boss_vel = world.bosses[0].boss_vel;
    let primary_boss_alive = world.bosses[0].boss_health.is_alive();
    let mut live_coop_bosses = [LiveBoss::default(); MAX_BOSSES - 1];
    let mut live_coop_count = 0;
    for player in world.bosses.others().iter().filter(|player| player.boss_health.is_alive()) {
        live_coop_bosses[live_coop_count] = LiveBoss { id: player.id, pos: player.boss_pos, vel: player.boss_vel };
        live_coop_count += 1;
    }
    let live_coop_bosses = &live_coop_bosses[..live_coop_count];

    // 1. Построение плоского массива позиций (SoA) и сетки плотностей Continuum Crowds
    world.scratch.prev_mob_positions.clear();
    for mob in &world.mobs {
        world.scratch.prev_mob_positions.push(mob.pos);
    }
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
    let mob_timing = crate::bench::audit_timing::scope(crate::bench::audit_timing::Section::MobLoop);
    if is_headless {
        world.mobs.iter_mut().enumerate().for_each(|(idx, mob)| {
            update_single_mob(
                idx,
                mob,
                boss_pos,
                primary_boss_alive,
                live_coop_bosses,
                crowd_grid,
                prev_positions,
                spatial_grid,
                dt,
            );
        });
    } else {
        world.mobs.par_iter_mut().enumerate().for_each(|(idx, mob)| {
            update_single_mob(
                idx,
                mob,
                boss_pos,
                primary_boss_alive,
                live_coop_bosses,
                crowd_grid,
                prev_positions,
                spatial_grid,
                dt,
            );
        });
    }

    #[cfg(feature = "allocation-profile")]
    drop(mob_timing);

    // 4. Перестроение Пространственной Сетки (Spatial Grid) для мгновенных запросов снарядов O(1)
    {
        #[cfg(feature = "allocation-profile")]
        let _timing = scope(Section::SpatialAfterMovement);
        world.rebuild_spatial_grid();
    }

    // 5. Обновление снарядов (включая активное самонаведение в полете)
    let primary_id = world.bosses[0].id;
    let mut owner_states = [(0, Vec2::ZERO, false); MAX_BOSSES];
    for (state, boss) in owner_states.iter_mut().zip(world.bosses.iter()) {
        *state = (boss.id, boss.boss_pos, boss.boss_inventory.has_passive(PassiveType::DivinityAura));
    }
    let boss_owner_states = &owner_states[..world.bosses.len()];
    let primary_has_divinity = boss_owner_states[0].2;

    let homing_buf = &mut world.scratch.homing_mobs;
    let divinity_buf = &mut world.scratch.divinity_mobs;
    for proj in &mut world.projectiles {
        if proj.lifetime <= 0.0 || proj.pierce == 0 {
            continue;
        }
        if proj.homing_strength > 0.0 {
            #[cfg(feature = "allocation-profile")]
            let _timing = scope(Section::Homing);
            let search_radius = 450.0f32;
            let mut closest_target_pos = None;
            let mut closest_target_vel = Vec2::ZERO;
            let mut min_dist_sq = search_radius * search_radius;

            if proj.faction == Faction::Boss {
                // Ищем ближайшего живого моба через Spatial Grid без аллокаций
                world.spatial_grid.query_nearby_into(proj.pos, search_radius, homing_buf);
                for &idx in homing_buf.iter() {
                    if let Some(mob) = world.mobs.get(idx) {
                        if mob.health.is_alive() {
                            let dist_sq = mob.pos.distance_squared(proj.pos);
                            if dist_sq < min_dist_sq {
                                min_dist_sq = dist_sq;
                                closest_target_pos = Some(mob.pos);
                                closest_target_vel = mob.vel;
                            }
                        }
                    }
                }
                // Если мобов в радиусе нет — проверяем живые алтари
                if closest_target_pos.is_none() {
                    for st in &world.structures {
                        if st.health.is_alive() {
                            let dist_sq = st.pos.distance_squared(proj.pos);
                            if dist_sq < min_dist_sq {
                                min_dist_sq = dist_sq;
                                closest_target_pos = Some(st.pos);
                                closest_target_vel = Vec2::ZERO;
                            }
                        }
                    }
                }
            } else if proj.faction == Faction::Director {
                if primary_boss_alive {
                    closest_target_pos = Some(boss_pos);
                    closest_target_vel = boss_vel;
                    min_dist_sq = proj.pos.distance_squared(boss_pos);
                }
                for player in live_coop_bosses {
                    let dist_sq = proj.pos.distance_squared(player.pos);
                    if dist_sq < min_dist_sq {
                        min_dist_sq = dist_sq;
                        closest_target_pos = Some(player.pos);
                        closest_target_vel = player.vel;
                    }
                }
            }

            if let Some(target_pos) = closest_target_pos {
                proj.vel = crate::core::math::calculate_proportional_navigation_vel(
                    proj.pos,
                    proj.vel,
                    target_pos,
                    closest_target_vel,
                    proj.homing_strength,
                    dt,
                );
            }
        }

        // Механика бумеранга (FaithBoomerang и HeavenlyJudgment):
        // После первой фазы полета плавно возвращается к выпустившему его боссу
        let owner_id = proj.owner_boss_id.unwrap_or(primary_id);
        let owner_state = boss_owner_states.iter().find(|&&(bid, _, _)| bid == owner_id);
        if let Some(src) = proj.source_weapon {
            let remaining_after_step = proj.lifetime - dt;
            if (src == WeaponType::FaithBoomerang && remaining_after_step < 0.65)
                || (src == WeaponType::HeavenlyJudgment && remaining_after_step < 0.70)
            {
                let return_pos = owner_state.map_or(boss_pos, |&(_, pos, _)| pos);
                let to_boss = (return_pos - proj.pos).normalize_or_zero();
                let current_spd = proj.vel.length().max(280.0);
                proj.vel = proj.vel.lerp(to_boss * current_spd, (5.0 * dt).min(1.0));
            }

            // Механика рикошета от стен арены (RunicPrism и SpatialShatter)
            if src == WeaponType::RunicPrism || src == WeaponType::SpatialShatter {
                let map_w = crate::core::MAP_WIDTH;
                let map_h = crate::core::MAP_HEIGHT;
                if (proj.pos.x <= 25.0 && proj.vel.x < 0.0) || (proj.pos.x >= map_w - 25.0 && proj.vel.x > 0.0) {
                    proj.vel.x = -proj.vel.x;
                }
                if (proj.pos.y <= 25.0 && proj.vel.y < 0.0) || (proj.pos.y >= map_h - 25.0 && proj.vel.y > 0.0) {
                    proj.vel.y = -proj.vel.y;
                }
            }
        }

        // Аура Божественности (DivinityAura): святой урон вокруг летящих снарядов владельца
        let owner_has_divinity = proj
            .owner_boss_id
            .map_or(primary_has_divinity, |_| owner_state.is_some_and(|&(_, _, has)| has));
        if owner_has_divinity && proj.faction == Faction::Boss {
            let aura_rad = 52.0;
            world.spatial_grid.query_nearby_into(proj.pos, aura_rad, divinity_buf);
            for &idx in divinity_buf.iter() {
                if let Some(mob) = world.mobs.get_mut(idx) {
                    if mob.health.is_alive() && mob.pos.distance_squared(proj.pos) < aura_rad * aura_rad {
                        mob.health.take_attributed_damage(35.0 * dt, &mut mob.last_hit_boss_id, proj.owner_boss_id);
                    }
                }
            }
        }

        proj.prev_pos = proj.pos;
        proj.pos += proj.vel * dt.min(proj.lifetime);
    }

    // Обновление таймеров электрических дуг молний
    world.presentation.age_lightning_arcs(dt);

    // 4. Обновление кислотных луж Босса (Чумные Сферы и Токсичный Мор)
    for pool in &mut world.acid_pools {
        pool.lifetime -= dt;
        if pool.is_director_source {
            continue;
        }

        // Лужи Босса наносят урон МОБАМ (Босса они не трогают)
        world.spatial_grid.query_nearby_into(pool.pos, pool.radius, homing_buf);
        for &idx in homing_buf.iter() {
            if let Some(mob) = world.mobs.get_mut(idx) {
                if mob.pos.distance_squared(pool.pos) < pool.radius * pool.radius {
                    if !mob.resistances.is_immune_to(DamageType::Poison) {
                        mob.status.apply_poison_from(2.5, pool.dps * 0.5, pool.owner_boss_id);
                    }
                    if pool.corrosive {
                        // Разъедает плоскую броню
                        mob.resistances.flat_armor = (mob.resistances.flat_armor - dt * 2.0).max(0.0);
                    }
                    world.damage_queue.push(DamagePacket::mob(
                        Some(0),
                        idx,
                        mob.id,
                        pool.dps * dt,
                        DamageType::Poison,
                        0.5,
                    ).with_owner(pool.owner_boss_id));
                }
            }
        }
    }
    world.acid_pools.retain(|p| p.lifetime > 0.0);

    // 4.1 Чумные Споры Директора: периодический урон отравления (Poison DoT по Боссу)
    if world.bosses[0].boss_poison_timer > 0.0 {
        world.bosses[0].boss_poison_timer = (world.bosses[0].boss_poison_timer - dt).max(0.0);
        let dps = world.bosses[0].boss_poison_dps;
        world.total_damage_dealt_to_boss += world.bosses[0].apply_poison_hazard(dps, dt);

        if world.bosses[0].boss_poison_timer <= 0.0 {
            world.bosses[0].boss_poison_dps = 0.0;
        }

        if world.presentation_enabled() && crate::core::visual_rand::gen_range(0.0, 1.0) < 0.25 {
            world.emit_particle(crate::ecs::world::ParticleEntity {
                pos: world.bosses[0].boss_pos + Vec2::new(crate::core::visual_rand::gen_range(-14.0, 14.0), crate::core::visual_rand::gen_range(-14.0, 14.0)),
                vel: Vec2::new(crate::core::visual_rand::gen_range(-10.0, 10.0), crate::core::visual_rand::gen_range(-25.0, -8.0)),
                color: Color::new(0.65, 0.15, 0.85, 0.75),
                radius: 2.2,
                lifetime: 0.35,
                max_lifetime: 0.35,
            });
        }
    } else {
        world.bosses[0].boss_poison_dps = 0.0;
    }

    // 4.2 Чумные Споры Директора: защитные миазмы вокруг Алтарей Крови
    let pestilence_lvl = world.directors.first().map_or(0, |d| d.grade_pestilence);
    if pestilence_lvl > 0 {
        let miasma_radius = 160.0f32;
        let miasma_dps = 10.0 + (pestilence_lvl as f32) * 2.5;
        for st in &world.structures {
            if crate::content::structures::is_altar_structure_type(st.structure_type) && world.bosses[0].boss_pos.distance_squared(st.pos) < miasma_radius * miasma_radius {
                world.total_damage_dealt_to_boss += world.bosses[0].apply_poison_hazard(miasma_dps, dt);
                break;
            }
        }
    }

    // 4.3 Физическая коллизия Босса со Стенами-Баррикадами
    for st in &world.structures {
        if st.structure_type == crate::content::structures::STRUCTURE_WALL && st.health.is_alive() {
            let diff = world.bosses[0].boss_pos - st.pos;
            let dist_sq = diff.length_squared();
            let min_dist = 18.0 + st.radius; // 18 + 25 = 43.0 px
            if dist_sq < min_dist * min_dist && dist_sq > 0.001 {
                let dist = dist_sq.sqrt();
                let normal = diff / dist;
                world.bosses[0].boss_pos = st.pos + normal * min_dist;

                // Скольжение вдоль стены: устраняем составляющую скорости, направленную внутрь баррикады
                let normal_vel = world.bosses[0].boss_vel.dot(normal);
                if normal_vel < 0.0 {
                    world.bosses[0].boss_vel -= normal * normal_vel;
                }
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
            .iter()
            .any(|g| g.is_magnet && g.pos.distance_squared(pos) < r_sq);
        magnet_bosses[magnet_count] = (pos, r_sq, picked_magnet);
        magnet_count += 1;
    }

    let magnet_bosses = &magnet_bosses[..magnet_count];
    if !magnet_bosses.is_empty() {
        let any_magnet_active = magnet_bosses.iter().any(|&(_, _, m)| m);
        for gem in &mut world.gems {
            let mut best_target: Option<(Vec2, f32, bool)> = None;
            for &(b_pos, r_sq, b_magnet) in magnet_bosses {
                if any_magnet_active && !b_magnet {
                    continue;
                }
                let dist_sq = b_pos.distance_squared(gem.pos);
                if (any_magnet_active || dist_sq < r_sq)
                    && dist_sq > 1.0
                    && best_target.map_or(true, |(_, best_sq, _)| dist_sq < best_sq)
                {
                    best_target = Some((b_pos, dist_sq, any_magnet_active));
                }
            }
            if let Some((target_pos, dist_sq, is_global_magnet)) = best_target {
                let dist = dist_sq.sqrt().max(1.0);
                let dir = (target_pos - gem.pos) / dist;
                let pull_speed = if is_global_magnet { 550.0 } else { 280.0 };
                gem.pos += dir * (pull_speed * dt);
            }
        }
    }

    world.age_local_effects(dt);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mob_steering_prioritizes_assigned_boss_then_live_roster_order() {
        let primary_pos = Vec2::X;
        let live_coop = [
            LiveBoss { id: 5, pos: Vec2::Y, vel: Vec2::ZERO },
            LiveBoss { id: 2, pos: Vec2::NEG_X, vel: Vec2::ZERO },
        ];
        let mut mob = MobEntity::new_test(20, Vec2::ZERO, 1);
        assert_eq!(mob_target_pos(&mob, primary_pos, true, &live_coop), primary_pos);
        assert_eq!(mob_target_pos(&mob, primary_pos, false, &live_coop), Vec2::Y);

        mob.target_boss_id = Some(2);
        assert_eq!(mob_target_pos(&mob, primary_pos, true, &live_coop), Vec2::NEG_X);
        mob.target_boss_id = Some(3);
        assert_eq!(mob_target_pos(&mob, primary_pos, false, &live_coop), Vec2::Y);
        assert_eq!(mob_target_pos(&mob, primary_pos, false, &[]), primary_pos);
    }
}
