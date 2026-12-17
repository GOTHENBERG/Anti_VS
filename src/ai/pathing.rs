use glam::Vec2;
use crate::core::{MAP_WIDTH, MAP_HEIGHT};
use crate::ecs::world::World;

/// Комплексные данные навигации по ключевым точкам (Алтари Крови и супер-предметы "Магнит")
#[derive(Clone, Debug)]
pub struct StrategicNavData {
    pub altar_count: usize,
    pub closest_altar_pos: Option<Vec2>,
    pub second_altar_pos: Option<Vec2>,
    /// Время (в секундах) перехода от текущей позиции Босса до Точки A (ближайший алтарь)
    pub time_to_closest_altar: f32,
    /// Время (в секундах) перехода от Точки Y (Алтарь 1) до Точки Z (Алтарь 2 или кластер опыта)
    pub time_chained_y_to_z: f32,

    // Данные по супер-кристаллам "Магнит" (Super-Gem Vacuum)
    pub has_active_magnet: bool,
    pub closest_magnet_pos: Option<Vec2>,
    pub time_to_closest_magnet: f32,
    pub time_magnet_to_altar: f32,
}

/// Модуль навигации, оценки траекторий и кинематического времени перемещения (Kinematic Waypoint Estimation)
pub struct WaypointPlanner;

impl WaypointPlanner {
    /// Рассчитывает прогнозируемое время перемещения от точки From до точки To
    /// с учетом эффективной скорости Босса, сопротивления плотности толпы и кулдауна рывка.
    pub fn estimate_travel_time(world: &World, actor: usize, from: Vec2, to: Vec2) -> f32 {
        let diff = to - from;
        let dist = diff.length();
        if dist < 1.0 {
            return 0.0;
        }

        // Базовая скорость босса с учетом пассивок и возвышений
        let base_speed = world.bosses.boss_inventory[actor].get_movement_speed(160.0);

        // Проверяем плотность мобов вдоль отрезка (трассировка пути)
        // Сэмплируем 3 контрольные точки вдоль прямой для оценки сопротивления среды
        let mut crowd_drag = 1.0f32;
        let samples = 3;
        for s in 1..=samples {
            let t = s as f32 / (samples as f32 + 1.0);
            let sample_pos = from.lerp(to, t);
            let nearby = world.spatial_grid.query_nearby(sample_pos, 70.0).len();
            if nearby > 5 {
                // Плотная толпа на пути замедляет продвижение на 15-40%
                crowd_drag += (nearby as f32 * 0.03).min(0.6);
            }
        }

        let effective_speed = (base_speed / crowd_drag).max(40.0);

        // Учитываем наличие готового рывка: если рывок готов, он срезает 180 пикселей пути мгновенно!
        let distance_after_dash = if world.bosses.boss_dash_cooldown[actor] <= 0.0 && dist > 180.0 {
            dist - 180.0
        } else {
            dist
        };

        distance_after_dash / effective_speed
    }

    /// Рассчитывает время перемещения по цепочке точек:
    /// Сначала: Текущая позиция Босса -> Точка A
    /// Затем: Точка Y -> Точка Z (например, от Алтаря 1 до Алтаря 2 или скопления опыта)
    pub fn estimate_chained_travel_time(world: &World, actor: usize, to_a: Vec2, from_y: Vec2, to_z: Vec2) -> (f32, f32) {
        let time_to_a = Self::estimate_travel_time(world, actor, world.bosses.boss_pos[actor], to_a);
        let time_y_to_z = Self::estimate_travel_time(world, actor, from_y, to_z);
        (time_to_a, time_y_to_z)
    }

    /// Извлекает точные координаты всех активных Алтарей Крови и Магнитов,
    /// рассчитывая траектории и время перехода между ключевыми точками
    pub fn calculate_strategic_navigation(world: &World, actor: usize) -> StrategicNavData {
        let boss_pos = world.bosses.boss_pos[actor];

        // Навигация не задаёт боссу обязательную цель: активные обелиски доступны
        // через отдельные сенсоры политики и могут конкурировать с алтарями и мобами.
        let mut altars: Vec<Vec2> = world.structures
            .iter()
            .filter(|s| crate::content::structures::is_altar_structure_type(s.structure_type) && s.health.is_alive())
            .map(|s| s.pos)
            .collect();

        altars.sort_by(|a, b| {
            let d_a = a.distance_squared(boss_pos);
            let d_b = b.distance_squared(boss_pos);
            d_a.partial_cmp(&d_b).unwrap_or(std::cmp::Ordering::Equal)
        });

        let altar_count = altars.len();
        let closest_altar = altars.first().copied();
        let second_altar = altars.get(1).copied();

        let (time_to_closest_altar, time_chained_y_to_z) = match (closest_altar, second_altar) {
            (Some(a), Some(b)) => {
                let t_a = Self::estimate_travel_time(world, actor, boss_pos, a);
                let t_chain = Self::estimate_travel_time(world, actor, a, b);
                (t_a, t_chain)
            }
            (Some(a), None) => {
                let t_a = Self::estimate_travel_time(world, actor, boss_pos, a);
                let z_target = Self::find_densest_gem_cluster(world, a).unwrap_or(Vec2::new(MAP_WIDTH * 0.5, MAP_HEIGHT * 0.5));
                let t_chain = Self::estimate_travel_time(world, actor, a, z_target);
                (t_a, t_chain)
            }
            (None, _) => (0.0, 0.0),
        };

        // 2. Поиск супер-предметов "Магнит" на всей карте (глобальный радар)
        let mut magnets: Vec<Vec2> = world.gems.is_magnet.iter().enumerate()
            .filter_map(|(slot, &is_magnet)| is_magnet.then(|| world.gems.pos[slot]))
            .collect();

        magnets.sort_by(|a, b| {
            let d_a = a.distance_squared(boss_pos);
            let d_b = b.distance_squared(boss_pos);
            d_a.partial_cmp(&d_b).unwrap_or(std::cmp::Ordering::Equal)
        });

        let closest_magnet = magnets.first().copied();
        let has_active_magnet = closest_magnet.is_some();

        let (time_to_closest_magnet, time_magnet_to_altar) = if let Some(m_pos) = closest_magnet {
            let t_m = Self::estimate_travel_time(world, actor, boss_pos, m_pos);
            let t_m_to_altar = if let Some(a_pos) = closest_altar {
                Self::estimate_travel_time(world, actor, m_pos, a_pos)
            } else {
                0.0
            };
            (t_m, t_m_to_altar)
        } else {
            (0.0, 0.0)
        };

        StrategicNavData {
            altar_count,
            closest_altar_pos: closest_altar,
            second_altar_pos: second_altar,
            time_to_closest_altar,
            time_chained_y_to_z,
            has_active_magnet,
            closest_magnet_pos: closest_magnet,
            time_to_closest_magnet,
            time_magnet_to_altar,
        }
    }

    /// Находит ближайший к точке центр скопления кристаллов опыта
    fn find_densest_gem_cluster(world: &World, near: Vec2) -> Option<Vec2> {
        let (&first, rest) = world.gems.pos.split_first()?;
        let mut closest_gem = first;
        let mut min_d_sq = closest_gem.distance_squared(near);
        for &pos in rest {
            let d_sq = pos.distance_squared(near);
            if d_sq < min_d_sq {
                min_d_sq = d_sq;
                closest_gem = pos;
            }
        }
        Some(closest_gem)
    }
}

#[cfg(test)]
mod gem_columns_tests {
    use super::*;
    use crate::ecs::world::SoulGemEntity;

    #[test]
    fn nav_gem_scan_keeps_stable_ties_across_compaction() {
        let mut world = World::seeded(15, true);
        world.gems.clear();
        let near = Vec2::new(1600.0, 1200.0);
        assert_eq!(WaypointPlanner::find_densest_gem_cluster(&world, near), None);
        for (id, (x, y)) in [(300.0, 0.0), (-15.0, 0.0), (15.0, 0.0), (0.0, 500.0)].into_iter().enumerate() {
            world.gems.push(SoulGemEntity { id, pos: near + Vec2::new(x, y), xp_value: 1.0, is_magnet: false });
        }
        assert_eq!(WaypointPlanner::find_densest_gem_cluster(&world, near), Some(near - Vec2::new(15.0, 0.0)));
        world.gems.retain(|gem| gem.id != 1);
        assert_eq!(WaypointPlanner::find_densest_gem_cluster(&world, near), Some(near + Vec2::new(15.0, 0.0)));
    }
}
