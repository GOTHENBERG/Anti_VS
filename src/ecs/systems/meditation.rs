use glam::Vec2;
use crate::presentation::*;
use crate::ecs::components::inventory::PassiveType;
use crate::ecs::world::World;

pub fn update_meditation(world: &mut World, actor: usize, dt: f32) {
    update_meditation_with_presentation(&mut NoPresentation, world, actor, dt)
}

pub fn update_meditation_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, actor: usize, dt: f32) {
    let boss_pos = world.bosses.boss_pos[actor];
    let is_still = world.bosses.boss_vel[actor].length_squared() < 25.0;

    // Снижаем таймер кулдауна после получения урона (3.0 сек)
    if world.bosses.boss_damage_taken_timer[actor] > 0.0 {
        world.bosses.boss_damage_taken_timer[actor] = (world.bosses.boss_damage_taken_timer[actor] - dt).max(0.0);
    }

    // Медитация работает ТОЛЬКО если:
    // 1) Босс стоит на месте (скорость < 5 px/sec)
    // 2) Рядом нет врагов (строго ближе 300 px)
    // 3) Босс НЕ получал урон последние 3 секунды (boss_damage_taken_timer <= 0.0)
    const DANGER_RADIUS: f32 = 300.0;
    if is_still && world.bosses.boss_damage_taken_timer[actor] <= 0.0
        && !world.spatial_grid.any_nearby(boss_pos, DANGER_RADIUS, |idx| {
            world.mobs.visible().positions().get(idx)
                .is_some_and(|pos| pos.distance_squared(boss_pos) < DANGER_RADIUS * DANGER_RADIUS)
        })
    {
        let prev_still = world.bosses.boss_still_time[actor];
        world.bosses.boss_still_time[actor] += dt;

        // Если стоит более 1.2 секунды подряд -> медитация активирована!
        if world.bosses.boss_still_time[actor] >= 1.2 {
            if prev_still < 1.2 {
                presentation.push_audio(AudioEvent::Meditation);
                presentation.add_floating_text(boss_pos + Vec2::new(0.0, -35.0), format_args!("МЕДИТАЦИЯ (+HP, +XP)"), Tint::Green, 2.0);
            }
            // Восстановление 2% от максимального здоровья в секунду
            let heal_amount = world.bosses.boss_health[actor].max * 0.02 * dt;
            world.bosses.boss_health[actor].heal(heal_amount);

            // Получение +30 опыта в секунду
            let xp_gain = 30.0 * dt;
            world.grant_shared_boss_xp(xp_gain);
            crate::ecs::systems::coop::apply_pending_level_ups_with_presentation(presentation, world, actor);

            // Визуальные частицы медитации (зеленые и золотые искры вокруг босса)
            presentation.cue(Cue::MeditationSpark { pos: boss_pos });
        }
    } else {
        if world.bosses.boss_still_time[actor] >= 1.2 { presentation.push_audio(AudioEvent::MeditationEnd); }
        world.bosses.boss_still_time[actor] = 0.0;
    }

    // 2. РЕГЕНЕРАЦИЯ И КОМАНДНАЯ АУРА ОТ СПОРОВОГО МИЦЕЛИЯ (АСТРАЛЬНЫЕ ГРИБЫ)
    // Работает ВНЕ ЗАВИСИМОСТИ от врагов и урона — главное стоять на месте!
    // В радиусе ауры (растущем с уровнем) исцеляет всех живых союзных боссов!
    let mushroom_lvl = world.bosses.boss_inventory[actor].get_passive_level(PassiveType::SporeMushroom);
    if mushroom_lvl > 0 && is_still {
        let prev_mush = world.bosses.boss_mushroom_still_time[actor];
        world.bosses.boss_mushroom_still_time[actor] += dt;

        // Активация через 0.4 секунды после полной остановки
        if world.bosses.boss_mushroom_still_time[actor] >= 0.4 {
            let heal_per_sec = 18.0 * (mushroom_lvl as f32) + world.bosses.boss_health[actor].max * 0.015 * (mushroom_lvl as f32);
            let heal_amount = heal_per_sec * dt;
            world.bosses.boss_health[actor].heal(heal_amount);

            // Командная аура исцеления для союзников в радиусе
            let aura_radius = 160.0 + (mushroom_lvl as f32) * 50.0;
            let aura_r2 = aura_radius * aura_radius;
            for other in world.bosses.other_indices(actor) {
                let coop = world.bosses.row_mut(other);
                if coop.boss_health.is_alive() && coop.boss_pos.distance_squared(boss_pos) <= aura_r2 {
                    coop.boss_health.heal(heal_amount);
                }
            }

            // Текстовая плашка восстановления раз в секунду
            if prev_mush < 0.4 { presentation.push_audio(AudioEvent::Spores); }
            if presentation.enabled() && (prev_mush < 0.4 || (world.bosses.boss_mushroom_still_time[actor] % 1.0 < dt)) {
                presentation.add_floating_text(
                    boss_pos + Vec2::new(0.0, -48.0),
                    format_args!("+{:.0} HP (МИЦЕЛИЙ AURA)", heal_per_sec),
                    Tint::MushroomHeal,
                    0.85,
                );
            }

            // Специфичная анимация: биолюминесцентные споры по радиусу ауры
            presentation.cue(Cue::MushroomSpores { pos: boss_pos, radius: aura_radius });
        }
    } else {
        world.bosses.boss_mushroom_still_time[actor] = 0.0;
    }

    // Обработка мицелия у кооперативных боссов
    for i in world.bosses.other_indices(actor) {
        let coop_mush_lvl = world.bosses.boss_inventory[i].get_passive_level(PassiveType::SporeMushroom);
        let is_still = world.bosses.boss_vel[i].length_squared() < 25.0;
        let c_pos = world.bosses.boss_pos[i];
        let c_max = world.bosses.boss_health[i].max;

        if coop_mush_lvl > 0 && is_still && world.bosses.boss_health[i].is_alive() {
            let heal_per_sec = 18.0 * (coop_mush_lvl as f32) + c_max * 0.015 * (coop_mush_lvl as f32);
            let heal_amount = heal_per_sec * dt;
            world.bosses.boss_health[i].heal(heal_amount);

            let aura_radius = 160.0 + (coop_mush_lvl as f32) * 50.0;
            let aura_r2 = aura_radius * aura_radius;

            if world.bosses.boss_health[actor].is_alive() && world.bosses.boss_pos[actor].distance_squared(c_pos) <= aura_r2 {
                world.bosses.boss_health[actor].heal(heal_amount);
            }

            for j in world.bosses.other_indices(actor) {
                if i != j && world.bosses.boss_health[j].is_alive() && world.bosses.boss_pos[j].distance_squared(c_pos) <= aura_r2 {
                    world.bosses.boss_health[j].heal(heal_amount);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::spatial_grid::SpatialGridBackend;
    use crate::ecs::components::inventory::{PassiveSlot, PassiveType};
    use crate::ecs::world::MobEntity;

    #[test]
    fn meditation_preserves_danger_and_cooldown_boundaries() {
        for backend in [SpatialGridBackend::DenseCsr, SpatialGridBackend::DenseLinked, SpatialGridBackend::HashedLinked] {
            let mut world = World::seeded(1, true);
            world.spatial_grid.set_backend(backend);
            let center = Vec2::splat(1024.0);
            world.bosses.boss_pos[0] = center;
            world.mobs.push(MobEntity::new_test(10, center + Vec2::X * 300.0, 1));
            world.rebuild_spatial_grid();

            update_meditation(&mut world, 0, 0.05);
            assert_eq!(world.bosses.boss_still_time[0], 0.05);

            world.mobs.positions_mut()[0].x -= 1.0;
            world.mobs.row_mut(0).health.current = 0.0;
            world.rebuild_spatial_grid();
            update_meditation(&mut world, 0, 0.05);
            assert_eq!(world.bosses.boss_still_time[0], 0.0);

            world.mobs.clear();
            world.bosses.boss_damage_taken_timer[0] = 0.075;
            update_meditation(&mut world, 0, 0.05);
            assert_eq!(world.bosses.boss_still_time[0], 0.0);
            update_meditation(&mut world, 0, 0.05);
            assert_eq!(world.bosses.boss_still_time[0], 0.05);

            world.bosses.boss_vel[0] = Vec2::X * 5.0;
            update_meditation(&mut world, 0, 0.05);
            assert_eq!(world.bosses.boss_still_time[0], 0.0);
        }
    }

    #[test]
    fn test_spore_mushroom_team_aura_healing() {
        let mut world = World::new();
        world.is_headless = true;
        world.bosses.boss_pos[0] = Vec2::new(100.0, 100.0);
        world.bosses.boss_vel[0] = Vec2::ZERO;

        // Damage primary boss to 50 HP (max is 500+)
        world.bosses.boss_health[0].current = 50.0;

        // Equip SporeMushroom level 1 (radius = 160 + 50 = 210 px)
        world.bosses.boss_inventory[0].passives.push(PassiveSlot {
            kind: PassiveType::SporeMushroom,
            level: 1,
        });

        // Add Coop Boss 1 inside aura (dist 100 px < 210 px)
        world.add_coop_boss(2, Vec2::new(200.0, 100.0), "NearAlly".to_string(), 0);
        world.bosses.boss_health[1].current = 50.0;

        // Add Coop Boss 2 outside aura (dist 350 px > 210 px)
        world.add_coop_boss(3, Vec2::new(450.0, 100.0), "FarAlly".to_string(), 0);
        world.bosses.boss_health[2].current = 50.0;

        // Stand still for 0.5s to trigger mushroom aura (threshold is 0.4s)
        update_meditation(&mut world, 0, 0.5);

        // Primary boss and nearby ally should be healed
        assert!(world.bosses.boss_health[0].current > 50.0, "Primary boss should be healed by Spore Mushroom");
        assert!(world.bosses.boss_health[1].current > 50.0, "Nearby ally should receive team aura heal");

        // Far ally outside 210px should not be healed
        assert_eq!(world.bosses.boss_health[2].current, 50.0, "Far ally outside radius should not be healed");
    }
}
