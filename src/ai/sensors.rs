use glam::Vec2;
use std::cell::RefCell;
#[cfg(feature = "allocation-profile")]
use crate::audit_timing::{Section, scope};
use crate::content::structures::{can_place_blood_altar, BLOOD_ALTAR_COST};
use crate::ecs::components::combat::Faction;
use crate::ecs::components::inventory::{WeaponType, PassiveType};
use crate::ecs::world::World;
use crate::core::{MAP_WIDTH, MAP_HEIGHT, MAP_DIAGONAL};
use crate::ai::neural_net::{BOSS_DASH_BASE_COOLDOWN_SECONDS, INPUT_SIZE};

thread_local! {
    static SENSOR_GRID_BUFFER: RefCell<Vec<usize>> = RefCell::new(Vec::with_capacity(256));
    static SENSOR_STRUCTURE_BUFFER: RefCell<SensorStructureScratch> = RefCell::new(SensorStructureScratch::default());
}

struct AltarSensorData {
    pos: Vec2,
    dist: f32,
    hp_frac: f32,
    tier: u8,
}

struct ObeliskSensorData {
    pos: Vec2,
    dist: f32,
    active_hp: f32,
    is_active: bool,
}

#[derive(Default)]
struct SensorStructureScratch {
    altars: Vec<AltarSensorData>,
    obelisks: Vec<ObeliskSensorData>,
}

#[inline]
fn with_grid_buffer<F, R>(f: F) -> R
where
    F: FnOnce(&mut Vec<usize>) -> R,
{
    SENSOR_GRID_BUFFER.with(|cell| {
        let mut buf = cell.borrow_mut();
        buf.clear();
        f(&mut buf)
    })
}

pub(super) const BOSS_GRID: usize = 5;
const BOSS_CELL: f32 = 100.0;
const BOSS_HALF: f32 = 250.0;

#[inline]
fn boss_cell_of(dx: f32, dy: f32) -> Option<(usize, usize)> {
    if dx.abs() >= BOSS_HALF || dy.abs() >= BOSS_HALF {
        return None;
    }
    let c = ((dx + BOSS_HALF) / BOSS_CELL).floor() as isize;
    let r = ((dy + BOSS_HALF) / BOSS_CELL).floor() as isize;
    if r >= 0 && r < BOSS_GRID as isize && c >= 0 && c < BOSS_GRID as isize {
        Some((r as usize, c as usize))
    } else {
        None
    }
}

#[inline]
pub(super) fn visit_boss_mob_cells(
    world: &World,
    boss_pos: Vec2,
    mut visit: impl FnMut(usize, usize, usize),
) {
    let visible = world.mobs.visible();
    with_grid_buffer(|buf| {
        world.spatial_grid.query_nearby_into(boss_pos, BOSS_HALF + 8.0, buf);
        for &slot in buf.iter() {
            if let Some(&pos) = visible.positions().get(slot)
                && visible.health()[slot].is_alive()
                && let Some((row, col)) = boss_cell_of(pos.x - boss_pos.x, pos.y - boss_pos.y)
            {
                visit(row, col, slot);
            }
        }
    });
}

/// ============================================================================
/// СЕНСОРЫ БОССА — 260 входов (с полной топологической сетью расстояний)
/// ============================================================================
/// [0..100]   4 канала × сетка 5×5 (ячейка 100 px, охват 500×500 px):
///            канал 0 — мобы, канал 1 — снаряды Директора,
///            канал 2 — опасные зоны (миазмы алтарей, кислотные лужи Директора),
///            канал 3 — стены/границы карты.
/// [100..116] 16 радиальных секторов (250..600 px): все мобы с весом тира.
/// [116..124] Внутреннее состояние: HP, броня, готовность/КД рывка, уровень,
///            прогресс XP, скорость, прогресс медитации.
/// [124..130] Экономика Директора: души, доход, число алтарей, 3 грейда.
/// [130..135] Агрегаты угроз: TTI ближайшего снаряда, боковое смещение,
///            мобы в 160 px, стрелки в 400 px, элиты в 500 px.
/// [135..150] Цели и тактическая память: магнит, кристалл душ, флаг атаки алтаря,
///            время матча, недавний урон, дистанция до элиты, урон окружения,
///            параметры яда, дистанция промаха снаряда.
/// [150..174] 4 Алтаря Крови (4 × 6 = 24 входа): наличие, координаты (X, Y),
///            расстояние до босса, доля HP, тир.
/// [174..194] 4 Обелиска (4 × 5 = 20 входов): наличие, координаты (X, Y),
///            расстояние до босса, статус активности/HP.
/// [194..199] Активный Разлом Обелиска (5 входов): наличие, таймер прорыва,
///            координаты (X, Y), расстояние до босса.
/// [199..205] Сеть расстояний Алтарь ↔ Алтарь (6 входов): парные расстояния (A1-A2, A1-A3, A1-A4, A2-A3, A2-A4, A3-A4).
/// [205..221] Полная двудольная матрица Алтари ↔ Обелиски (16 входов): расстояния от каждого из 4 алтарей до каждого из 4 обелисков.
/// [221..227] Сеть расстояний Обелиск ↔ Обелиск (6 входов): парные расстояния между всеми обелисками арены.
/// [227..231] Маршрутный коридор к Активному Разлому (4 входа): расстояние от каждого алтаря до точки прорыва.
/// [231..239] Граф ближайших соседей (8 входов): расстояние от каждого алтаря до ближайшего другого алтаря и ближайшего обелиска.
/// [239..255] 4 Союзника в коопе (4 × 4 = 16 входов): вектор dx, dy, HP, alive/revive статус.
/// [255..260] Глобальная арена и ориентация (5 входов): доля живых алтарей, активные обелиски, boss_facing (X, Y), средняя дистанция алтарей.
///
/// Ключевое отличие от старой версии: типы угроз больше не смешаны в один
/// скаляр, у снарядов есть time-to-impact, а собственные ресурсы Босса
/// (КД рывка, медитация) видны политике явно.
pub fn extract_boss_observations(world: &World, actor: usize) -> [f32; INPUT_SIZE] {
    #[cfg(feature = "allocation-profile")]
    let _timing = scope(Section::BossSensors);
    let obs = SENSOR_STRUCTURE_BUFFER.with_borrow_mut(|scratch| extract_boss_observations_with_scratch(world, actor, scratch));
    #[cfg(feature = "sensor-ablation")]
    let obs = super::sensor_ablation_features::apply_boss_variant(world, actor, obs);
    obs
}

fn extract_boss_observations_with_scratch(
    world: &World,
    actor: usize,
    scratch: &mut SensorStructureScratch,
) -> [f32; INPUT_SIZE] {
    let mut obs = [0.0f32; INPUT_SIZE];
    let boss = world.bosses.row(actor);
    let boss_pos = boss.boss_pos;
    let max_speed = boss.boss_inventory.get_movement_speed(160.0).max(1.0);

    const GRID: usize = BOSS_GRID;
    const CELL: f32 = BOSS_CELL;
    const HALF: f32 = BOSS_HALF;

    let mut mob_grid = [[0.0f32; GRID]; GRID];
    let mut proj_grid = [[0.0f32; GRID]; GRID];
    let mut hazard_grid = [[0.0f32; GRID]; GRID];
    let mut wall_grid = [[0.0f32; GRID]; GRID];

    #[inline]
    fn tier_threat(tier: u8) -> f32 {
        match tier {
            1 => 1.0,
            2 => 1.6,
            3 => 2.2,
            4 => 3.0,
            5 => 2.6,
            6 => 3.0,
            7 => 3.2,
            8 => 5.0,
            9 => 2.4,
            10 => 3.0,
            11 => 3.5,
            12 => 4.5,
            13 => 3.6,
            14 => 4.0,
            15 => 4.5,
            _ => 6.0,
        }
    }

    // --- 1. Ядро 5×5: мобы ---
    let visible = world.mobs.visible();
    let tiers = visible.tiers();
    let elite_flags = visible.elite_flags();
    visit_boss_mob_cells(world, boss_pos, |r, c, slot| {
        let elite = if elite_flags[slot] { 2.0 } else { 1.0 };
        mob_grid[r][c] += tier_threat(tiers[slot]) * elite;
    });

    // A single stable slot pass feeds the independent damage grid and closest-approach
    // reduction. Read trajectory columns only after the faction/lifetime/pierce gate.
    let mut best_tti = f32::MAX;
    let mut best_lateral = 0.0f32;
    let mut best_miss_distance = f32::MAX;
    let shots = &world.projectiles;
    for (slot, &faction) in shots.faction.iter().enumerate() {
        if faction != Faction::Director {
            continue;
        }
        let lifetime = shots.lifetime[slot];
        if lifetime <= 0.0 || shots.pierce[slot] == 0 {
            continue;
        }
        let relative_pos = shots.pos[slot] - boss_pos;
        if let Some((r, c)) = boss_cell_of(relative_pos.x, relative_pos.y) {
            proj_grid[r][c] += (shots.damage[slot] / 100.0).clamp(0.2, 2.0);
        }

        let relative_vel = shots.vel[slot] - boss.boss_vel;
        let relative_speed_sq = relative_vel.length_squared();
        if relative_speed_sq <= 1.0 {
            continue;
        }

        let t_closest = (-relative_pos.dot(relative_vel) / relative_speed_sq)
            .clamp(0.0, lifetime.max(0.0).min(3.0));
        let closest_offset = relative_pos + relative_vel * t_closest;
        let miss_distance = closest_offset.length();
        let danger_radius = 60.0 + shots.radius[slot].max(0.0);
        if miss_distance <= danger_radius && t_closest < best_tti {
            best_tti = t_closest;
            best_miss_distance = miss_distance;
            let lateral = relative_vel.x * relative_pos.y - relative_vel.y * relative_pos.x;
            best_lateral = (lateral / relative_pos.length().max(20.0)).clamp(-1.0, 1.0);
        }
    }

    // --- 1.2 Ядро 5×5: опасные зоны Директора ---
    let pools = &world.acid_pools;
    for (slot, &is_director_source) in pools.is_director_source.iter().enumerate() {
        if !is_director_source || pools.lifetime[slot] <= 0.0 {
            continue;
        }
        let pos = pools.pos[slot] - boss_pos;
        let radius_sq = (pools.radius[slot] + CELL * 0.4).powi(2);
        let hazard = (pools.dps[slot] / 20.0).clamp(0.3, 1.5);
        for r in 0..GRID {
            for c in 0..GRID {
                let px = -HALF + (c as f32 + 0.5) * CELL;
                let py = -HALF + (r as f32 + 0.5) * CELL;
                let dx = px - pos.x;
                let dy = py - pos.y;
                if dx * dx + dy * dy < radius_sq {
                    hazard_grid[r][c] += hazard;
                }
            }
        }
    }

    let pestilence_lvl = world.directors.first().map_or(0, |d| d.grade_pestilence);
    if pestilence_lvl > 0 {
        let miasma_radius = 160.0f32;
        let miasma_dps = 10.0 + (pestilence_lvl as f32) * 2.5;
        let structures = &world.structures;
        for (slot, health) in structures.health.iter().enumerate() {
            if !health.is_alive() {
                continue;
            }
            let pos = structures.pos[slot];
            let sdx = pos.x - boss_pos.x;
            let sdy = pos.y - boss_pos.y;
            if sdx.abs() > HALF + miasma_radius || sdy.abs() > HALF + miasma_radius {
                continue;
            }
            for r in 0..GRID {
                for c in 0..GRID {
                    let px = -HALF + (c as f32 + 0.5) * CELL;
                    let py = -HALF + (r as f32 + 0.5) * CELL;
                    let dx = px - sdx;
                    let dy = py - sdy;
                    if dx * dx + dy * dy < (miasma_radius + CELL * 0.4).powi(2) {
                        hazard_grid[r][c] += (miasma_dps / 25.0).clamp(0.3, 1.2);
                    }
                }
            }
        }
    }

    // --- 1.3 Ядро 5×5: стены карты ---
    for r in 0..GRID {
        for c in 0..GRID {
            let wx = boss_pos.x - HALF + (c as f32 + 0.5) * CELL;
            let wy = boss_pos.y - HALF + (r as f32 + 0.5) * CELL;
            if wx < 0.0 || wx > MAP_WIDTH || wy < 0.0 || wy > MAP_HEIGHT {
                wall_grid[r][c] = 1.0;
            }
        }
    }

    // Запись 4 каналов по 25 ячеек.
    let mut out_idx = 0usize;
    for grid in [&mob_grid, &proj_grid, &hazard_grid, &wall_grid] {
        for r in 0..GRID {
            for c in 0..GRID {
                obs[out_idx] = grid[r][c].clamp(0.0, 1.0);
                out_idx += 1;
            }
        }
    }
    debug_assert_eq!(out_idx, 100);

    // --- 2. Внешний пояс: 16 секторов, все мобы 250..600 px ---
    let mut outer = [0.0f32; 16];
    let mut mobs_160 = 0usize;
    let mut ranged_400 = 0usize;
    let mut elites_500 = 0usize;
    let mut nearest_elite_dist = f32::MAX;

    with_grid_buffer(|buf| {
        world.spatial_grid.query_nearby_into(boss_pos, 600.0, buf);
        for &idx in buf.iter() {
            if let Some(&pos) = visible.positions().get(idx) {
                if !visible.health()[idx].is_alive() {
                    continue;
                }
                let diff = pos - boss_pos;
                let tier = tiers[idx];
                let elite = elite_flags[idx];
                let dist = diff.length();
                if dist <= 160.0 {
                    mobs_160 += 1;
                }
                let is_ranged = crate::content::mobs::is_ranged_tier(tier);
                if is_ranged && dist <= 400.0 {
                    ranged_400 += 1;
                }
                if elite && dist <= 500.0 {
                    elites_500 += 1;
                }
                if elite {
                    nearest_elite_dist = nearest_elite_dist.min(dist);
                }
                if (250.0..=600.0).contains(&dist) {
                    let angle = diff.y.atan2(diff.x);
                    let norm = if angle < 0.0 { angle + std::f32::consts::TAU } else { angle };
                    let sector = ((norm / std::f32::consts::TAU) * 16.0) as usize % 16;
                    let weight = tier_threat(tier) * if elite { 2.0 } else { 1.0 };
                    outer[sector] += weight;
                }
            }
        }
    });
    for i in 0..16 {
        obs[100 + i] = (outer[i] / 6.0).clamp(0.0, 1.0);
    }

    // --- 3. Внутреннее состояние Босса [116..124] ---
    obs[116] = (boss.boss_health.current / boss.boss_health.max.max(1.0)).clamp(0.0, 1.0);
    obs[117] = boss.boss_resistances.flat_armor / (boss.boss_resistances.flat_armor + 30.0);
    obs[118] = if boss.boss_dash_cooldown <= 0.0 { 1.0 } else { 0.0 };
    obs[119] = (boss.boss_dash_cooldown / BOSS_DASH_BASE_COOLDOWN_SECONDS).clamp(0.0, 1.0);
    obs[120] = boss.boss_inventory.level as f32 / (boss.boss_inventory.level as f32 + 50.0);
    let xp_next = boss.boss_inventory.xp_to_next_level.max(1.0);
    obs[121] = (boss.boss_inventory.current_xp / xp_next).clamp(0.0, 1.0);
    // Честная оценка возможности и процесса медитации:
    let has_nearby_threat = mobs_160 > 0 || with_grid_buffer(|buf| {
        world.spatial_grid.query_nearby_into(boss_pos, 450.0, buf);
        buf.iter().any(|&idx| {
            visible.positions().get(idx).is_some_and(|&pos| {
                visible.health()[idx].is_alive() && pos.distance_squared(boss_pos) < 450.0 * 450.0
            })
        })
    });
    let can_meditate = !has_nearby_threat && boss.boss_damage_taken_timer <= 0.0;
    let is_meditating = can_meditate && boss.boss_still_time >= 2.0 && boss.boss_vel.length_squared() < 25.0;
    obs[122] = if is_meditating { 1.0 } else if can_meditate { 0.5 } else { 0.0 };
    obs[123] = (boss.boss_still_time / 2.0).clamp(0.0, 1.0);

    // --- 4. Экономика Директора [124..130] ---
    if let Some(dir) = world.directors.first() {
        obs[124] = dir.points / (dir.points + 1000.0);
        obs[125] = dir.income_rate / (dir.income_rate + 50.0);
        obs[126] = (world.structures.living_altar_slots().count() as f32 / 10.0).clamp(0.0, 1.0);
        obs[127] = dir.grade_fury as f32 / (dir.grade_fury as f32 + 10.0);
        obs[128] = dir.grade_carapace as f32 / (dir.grade_carapace as f32 + 10.0);
        obs[129] = dir.grade_pestilence as f32 / (dir.grade_pestilence as f32 + 10.0);
    }

    // --- 5. Агрегаты угроз [130..135] ---
    obs[130] = if best_tti.is_finite() {
        (1.0 / (1.0 + best_tti)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    obs[131] = best_lateral;
    obs[132] = (mobs_160 as f32 / 30.0).clamp(0.0, 1.5);
    obs[133] = (ranged_400 as f32 / 20.0).clamp(0.0, 1.5);
    obs[134] = (elites_500 as f32 / 5.0).clamp(0.0, 1.0);

    // --- 6. Цели и тактическая память [135..150] ---
    let mut closest_gem: Option<Vec2> = None;
    let mut closest_gem_dist_sq = 450.0f32 * 450.0;
    let mut closest_magnet: Option<Vec2> = None;
    let mut closest_magnet_dist_sq = f32::MAX;
    for (&pos, &is_magnet) in world.gems.pos.iter().zip(world.gems.is_magnet.iter()) {
        let d_sq = pos.distance_squared(boss_pos);
        if is_magnet && d_sq < closest_magnet_dist_sq {
            closest_magnet_dist_sq = d_sq;
            closest_magnet = Some(pos);
        }
        if d_sq < closest_gem_dist_sq {
            closest_gem_dist_sq = d_sq;
            closest_gem = Some(pos);
        }
    }

    obs[135] = if closest_magnet.is_some() { 1.0 } else { 0.0 };
    if let Some(m_pos) = closest_magnet {
        let diff = m_pos - boss_pos;
        obs[136] = (diff.x / MAP_WIDTH).clamp(-1.0, 1.0);
        obs[137] = (diff.y / MAP_HEIGHT).clamp(-1.0, 1.0);
        obs[138] = (diff.length() / max_speed / 20.0).clamp(0.0, 1.0);
    } else {
        obs[138] = 1.0;
    }
    if let Some(g_pos) = closest_gem {
        let diff = g_pos - boss_pos;
        obs[139] = (diff.x / 450.0).clamp(-1.0, 1.0);
        obs[140] = (diff.y / 450.0).clamp(-1.0, 1.0);
    }

    let structures = &world.structures;
    obs[141] = if structures.living_altar_slots().any(|slot| {
        let hp = &structures.health[slot];
        hp.current < hp.max * 0.99
    }) { 1.0 } else { 0.0 };

    let match_cap = world.match_rules.cap_seconds();
    obs[142] = (world.game_time / match_cap).clamp(0.0, 1.0);
    obs[143] = (boss.boss_inventory.damage_stats.melee_recent / 200.0).clamp(0.0, 1.0);
    obs[144] = (boss.boss_inventory.damage_stats.ranged_recent / 200.0).clamp(0.0, 1.0);
    obs[145] = if nearest_elite_dist.is_finite() {
        (nearest_elite_dist / 600.0).clamp(0.0, 1.0)
    } else {
        1.0
    };
    obs[146] = (boss.boss_inventory.damage_stats.hazard_recent / 200.0).clamp(0.0, 1.0);
    obs[147] = (boss.boss_poison_timer / 5.0).clamp(0.0, 1.0);
    obs[148] = (boss.boss_poison_dps / 200.0).clamp(0.0, 1.0);
    obs[149] = if best_miss_distance.is_finite() {
        (best_miss_distance / 160.0).clamp(0.0, 1.0)
    } else {
        1.0
    };

    let alive_altars = &mut scratch.altars;
    let obelisk_list = &mut scratch.obelisks;
    alive_altars.clear();
    obelisk_list.clear();
    let mut active_rift = None;
    for (slot, &kind) in structures.structure_type.iter().enumerate() {
        if kind == crate::content::structures::STRUCTURE_OBELISK {
            let hp = &structures.health[slot];
            let pos = structures.pos[slot];
            let is_active = structures.is_active[slot] && hp.is_alive();
            let active_hp = if is_active {
                (hp.current / hp.max.max(1.0)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            obelisk_list.push(ObeliskSensorData { pos, dist: pos.distance(boss_pos), active_hp, is_active });
            if is_active && active_rift.is_none() {
                active_rift = Some((pos, structures.state_timer[slot]));
            }
        }
        if let Some(tier) = crate::content::structures::altar_tier_from_structure_type(kind) {
            let hp = &structures.health[slot];
            if hp.is_alive() {
                let pos = structures.pos[slot];
                let hp_frac = (hp.current / hp.max.max(1.0)).clamp(0.0, 1.0);
                alive_altars.push(AltarSensorData { pos, dist: pos.distance(boss_pos), hp_frac, tier });
            }
        }
    }
    // Keep the model's nearest-slot order and the traversal used for its all-altar mean.
    alive_altars.sort_unstable_by(|a, b| a.dist.partial_cmp(&b.dist).unwrap_or(std::cmp::Ordering::Equal));
    obelisk_list.sort_unstable_by(|a, b| a.dist.partial_cmp(&b.dist).unwrap_or(std::cmp::Ordering::Equal));

    // --- 7. Структуры: 4 ближайших Алтаря Крови [150..174] (4 × 6 = 24 входа) ---
    for i in 0..4 {
        let base = 150 + i * 6;
        if let Some(altar) = alive_altars.get(i) {
            obs[base] = 1.0;
            obs[base + 1] = (altar.pos.x / MAP_WIDTH).clamp(0.0, 1.0);
            obs[base + 2] = (altar.pos.y / MAP_HEIGHT).clamp(0.0, 1.0);
            obs[base + 3] = (altar.dist / MAP_DIAGONAL).clamp(0.0, 1.0);
            obs[base + 4] = altar.hp_frac;
            obs[base + 5] = (altar.tier as f32 / 16.0).clamp(0.0, 1.0);
        } else {
            obs[base] = 0.0;
            obs[base + 1] = 0.0;
            obs[base + 2] = 0.0;
            obs[base + 3] = 1.0;
            obs[base + 4] = 0.0;
            obs[base + 5] = 0.0;
        }
    }

    // --- 8. Обелиски: 4 обелиска арены [174..194] (4 × 5 = 20 входов) ---
    // [exists, abs_x, abs_y, dist_to_boss, active_hp]
    for j in 0..4 {
        let base = 174 + j * 5;
        if let Some(ob) = obelisk_list.get(j) {
            obs[base] = 1.0;
            obs[base + 1] = (ob.pos.x / MAP_WIDTH).clamp(0.0, 1.0);
            obs[base + 2] = (ob.pos.y / MAP_HEIGHT).clamp(0.0, 1.0);
            obs[base + 3] = (ob.dist / MAP_DIAGONAL).clamp(0.0, 1.0);
            obs[base + 4] = ob.active_hp;
        } else {
            obs[base] = 0.0;
            obs[base + 1] = 0.0;
            obs[base + 2] = 0.0;
            obs[base + 3] = 1.0;
            obs[base + 4] = 0.0;
        }
    }

    // --- 9. Активный Разлом Обелиска [194..199] (5 входов) ---
    if let Some((rift_pos, state_timer)) = active_rift {
        obs[194] = 1.0;
        obs[195] = (state_timer / 20.0).clamp(0.0, 1.0);
        obs[196] = (rift_pos.x / MAP_WIDTH).clamp(0.0, 1.0);
        obs[197] = (rift_pos.y / MAP_HEIGHT).clamp(0.0, 1.0);
        obs[198] = (rift_pos.distance(boss_pos) / MAP_DIAGONAL).clamp(0.0, 1.0);
    } else {
        obs[194] = 0.0;
        obs[195] = 0.0;
        obs[196] = 0.0;
        obs[197] = 0.0;
        obs[198] = 1.0;
    }

    // --- 10. ТОПОЛОГИЧЕСКАЯ СЕТЬ РАССТОЯНИЙ (GRAPH DISTANCE NETWORK) [199..239] (40 входов) ---
    let get_altar_pos = |idx: usize| alive_altars.get(idx).map(|a| a.pos);
    let get_obelisk_pos = |idx: usize| obelisk_list.get(idx).map(|o| o.pos);

    // 10.1 Парные расстояния Алтарь ↔ Алтарь [199..205] (6 входов):
    let altar_pairs = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
    for (idx, &(i, j)) in altar_pairs.iter().enumerate() {
        obs[199 + idx] = match (get_altar_pos(i), get_altar_pos(j)) {
            (Some(p1), Some(p2)) => (p1.distance(p2) / MAP_DIAGONAL).clamp(0.0, 1.0),
            _ => 1.0,
        };
    }

    // 10.2 Полная двудольная матрица расстояний Алтари ↔ Обелиски [205..221] (16 входов):
    for i in 0..4 {
        for j in 0..4 {
            let slot = 205 + i * 4 + j;
            obs[slot] = match (get_altar_pos(i), get_obelisk_pos(j)) {
                (Some(ap), Some(op)) => (ap.distance(op) / MAP_DIAGONAL).clamp(0.0, 1.0),
                _ => 1.0,
            };
        }
    }

    // 10.3 Парные расстояния Обелиск ↔ Обелиск [221..227] (6 входов):
    let obelisk_pairs = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
    for (idx, &(i, j)) in obelisk_pairs.iter().enumerate() {
        obs[221 + idx] = match (get_obelisk_pos(i), get_obelisk_pos(j)) {
            (Some(p1), Some(p2)) => (p1.distance(p2) / MAP_DIAGONAL).clamp(0.0, 1.0),
            _ => 1.0,
        };
    }

    // 10.4 Маршрутный коридор к Активному Разлому [227..231] (4 входа):
    for i in 0..4 {
        obs[227 + i] = match (get_altar_pos(i), active_rift) {
            (Some(ap), Some((rp, _))) => (ap.distance(rp) / MAP_DIAGONAL).clamp(0.0, 1.0),
            _ => 1.0,
        };
    }

    // 10.5 Граф ближайших соседей и локальная кластеризация [231..239] (8 входов):
    for i in 0..4 {
        let base = 231 + i * 2;
        if let Some(ap) = get_altar_pos(i) {
            let mut min_altar_d = f32::MAX;
            for j in 0..alive_altars.len() {
                if i != j {
                    min_altar_d = min_altar_d.min(ap.distance(alive_altars[j].pos));
                }
            }
            obs[base] = if min_altar_d < f32::MAX {
                (min_altar_d / MAP_DIAGONAL).clamp(0.0, 1.0)
            } else {
                1.0
            };

            let mut min_obelisk_d = f32::MAX;
            for ob in obelisk_list.iter() {
                min_obelisk_d = min_obelisk_d.min(ap.distance(ob.pos));
            }
            obs[base + 1] = if min_obelisk_d < f32::MAX {
                (min_obelisk_d / MAP_DIAGONAL).clamp(0.0, 1.0)
            } else {
                1.0
            };
        } else {
            obs[base] = 1.0;
            obs[base + 1] = 1.0;
        }
    }

    // --- 11. Союзники: 4 других босса команды [239..255] (16 входов) ---
    let mut ally_slots = [(0.0f32, 0.0f32, 0.0f32, -1.0f32, f32::MAX); 4];
    let mut ally_count = 0usize;

    // The policy was trained on the first four slots from the actor's view,
    // then sorted by distance within that subset.
    for (slot, player) in ally_slots.iter_mut().zip(world.bosses.others_in_context(actor)) {
        let hp = (player.boss_health.current / player.boss_health.max.max(1.0)).clamp(0.0, 1.0);
        let alive_status = if player.boss_health.is_alive() {
            1.0
        } else if player.revive_progress > 0.0 {
            -1.0 + (player.revive_progress / crate::ecs::systems::coop::REVIVE_SECONDS).clamp(0.0, 1.0) * 0.9
        } else {
            -1.0
        };
        let diff = player.boss_pos - boss_pos;
        *slot = (
            (diff.x / MAP_WIDTH).clamp(-1.0, 1.0),
            (diff.y / MAP_HEIGHT).clamp(-1.0, 1.0),
            hp,
            alive_status,
            diff.length_squared(),
        );
        ally_count += 1;
    }
    ally_slots[..ally_count].sort_unstable_by(|a, b| a.4.partial_cmp(&b.4).unwrap_or(std::cmp::Ordering::Equal));

    for (index, (dx, dy, hp, alive, _)) in ally_slots.iter().enumerate() {
        let base = 239 + index * 4;
        obs[base] = *dx;
        obs[base + 1] = *dy;
        obs[base + 2] = *hp;
        obs[base + 3] = *alive;
    }

    // --- 12. Глобальная арена и вектор движения [255..260] (5 входов) ---
    obs[255] = (alive_altars.len() as f32 / 12.0).clamp(0.0, 1.0);
    obs[256] = (obelisk_list.iter().filter(|o| o.is_active).count() as f32 / 4.0).clamp(0.0, 1.0);
    obs[257] = boss.boss_facing.x.clamp(-1.0, 1.0);
    obs[258] = boss.boss_facing.y.clamp(-1.0, 1.0);

    let mut total_pair_dist = 0.0f32;
    let mut pair_count = 0usize;
    for i in 0..alive_altars.len() {
        for j in (i + 1)..alive_altars.len() {
            total_pair_dist += alive_altars[i].pos.distance(alive_altars[j].pos);
            pair_count += 1;
        }
    }
    obs[259] = if pair_count > 0 {
        ((total_pair_dist / pair_count as f32) / MAP_DIAGONAL).clamp(0.0, 1.0)
    } else {
        1.0
    };

    obs
}

/// ============================================================================
/// СЕНСОРЫ ДИРЕКТОРА — 177 входов (итого 260 + 177 = 437 признаков)
/// ============================================================================
pub const BOSS_OBS_SIZE: usize = INPUT_SIZE;
pub const DIRECTOR_INPUT_SIZE: usize = crate::ai::neural_net::DIRECTOR_INPUT_SIZE;
pub const TOTAL_SENSOR_SCHEMA_DIM: usize = BOSS_OBS_SIZE + DIRECTOR_INPUT_SIZE;
pub const SENSOR_SCHEMA_VERSION: u32 = 12;
pub const DIRECTOR_ALTAR_SLOT_COUNT: usize = 25;

const _: () = assert!(BOSS_OBS_SIZE == 260);
const _: () = assert!(DIRECTOR_INPUT_SIZE == 177);
const _: () = assert!(TOTAL_SENSOR_SCHEMA_DIM == 437);

/// Expected value when an optional entity or group of entities is absent.
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum SensorMissing {
    /// The observation still uses its ordinary formula.
    Computed,
    Constant(f32),
    /// An empty team slot uses map origin as its position.
    MapOrigin,
}

/// A numbered observation or a strided group of equal observations.
/// Group members are numbered from zero in input array order.
#[derive(Clone, Copy, Debug)]
pub struct SensorFeature {
    pub start: usize,
    pub count: usize,
    pub stride: usize,
    pub key: &'static str,
    pub encoding: &'static str,
    pub range: Option<(f32, f32)>,
    pub missing: SensorMissing,
}

impl SensorFeature {
    pub fn indices(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.count).map(|member| self.start + member * self.stride)
    }
}

const UNIT: Option<(f32, f32)> = Some((0.0, 1.0));
const SIGNED: Option<(f32, f32)> = Some((-1.0, 1.0));
const ZERO: SensorMissing = SensorMissing::Constant(0.0);
const ONE: SensorMissing = SensorMissing::Constant(1.0);

const fn feature(
    start: usize,
    key: &'static str,
    encoding: &'static str,
    range: Option<(f32, f32)>,
    missing: SensorMissing,
) -> SensorFeature {
    feature_group([start, 1, 1], key, encoding, range, missing)
}

const fn feature_group(
    [start, count, stride]: [usize; 3],
    key: &'static str,
    encoding: &'static str,
    range: Option<(f32, f32)>,
    missing: SensorMissing,
) -> SensorFeature {
    SensorFeature { start, count, stride, key, encoding, range, missing }
}
pub const BOSS_SENSOR_FEATURES: &[SensorFeature] = &[
    feature_group([0, 25, 1], "mob.cell", "5x5 row-major, relative 100 px cells; tier threat doubled for elites", UNIT, ZERO),
    feature_group([25, 25, 1], "projectile.cell", "5x5 row-major; sum of hostile projectile damage/100 clamped to 0.2..2 per projectile", UNIT, ZERO),
    feature_group([50, 25, 1], "hazard.cell", "5x5 row-major; hostile acid DPS/20 (0.3..1.5) plus miasma DPS/25 (0.3..1.2)", UNIT, ZERO),
    feature_group([75, 25, 1], "wall.cell", "5x5 row-major, relative 100 px cells; cell center outside map", UNIT, ZERO),
    feature_group([100, 16, 1], "mob.outer_sector", "threat weight/6, 250..600 px, angle measured from +X", UNIT, ZERO),
    feature(116, "hp", "health/max health", UNIT, SensorMissing::Computed),
    feature(117, "armor", "armor/(armor+30)", None, SensorMissing::Computed),
    feature(118, "dash_ready", "binary", UNIT, SensorMissing::Computed),
    feature(119, "dash_cooldown", "seconds/base dash cooldown", UNIT, SensorMissing::Computed),
    feature(120, "level", "level/(level+50)", UNIT, SensorMissing::Computed),
    feature(121, "xp_progress", "current XP/required XP", UNIT, SensorMissing::Computed),
    feature(122, "meditation", "0 blocked, 0.5 possible, 1 active", UNIT, SensorMissing::Computed),
    feature(123, "stationary_time", "seconds/2", UNIT, SensorMissing::Computed),
    feature(124, "director.points", "points/(points+1000)", UNIT, ZERO),
    feature(125, "director.income", "rate/(rate+50)", UNIT, ZERO),
    feature(126, "director.live_altars", "count/10", UNIT, ZERO),
    feature(127, "director.fury", "grade/(grade+10)", UNIT, ZERO),
    feature(128, "director.carapace", "grade/(grade+10)", UNIT, ZERO),
    feature(129, "director.pestilence", "grade/(grade+10)", UNIT, ZERO),
    feature(130, "projectile.urgency", "1/(1+closest approach in seconds), within 60 px plus projectile radius", UNIT, SensorMissing::Constant(1.0 / (1.0 + f32::MAX))),
    feature(131, "projectile.lateral", "relative velocity cross relative position / max(relative distance, 20 px)", SIGNED, ZERO),
    feature(132, "mob.near_count", "live mob count within 160 px/30", Some((0.0, 1.5)), ZERO),
    feature(133, "mob.ranged_count", "ranged mob count within 400 px/20", Some((0.0, 1.5)), ZERO),
    feature(134, "mob.elite_count", "elite mob count within 500 px/5", UNIT, ZERO),
    feature(135, "magnet.present", "binary", UNIT, ZERO),
    feature(136, "magnet.dx", "relative x/map width", SIGNED, ZERO),
    feature(137, "magnet.dy", "relative y/map height", SIGNED, ZERO),
    feature(138, "magnet.arrival_time", "distance/(boss speed*20 seconds)", UNIT, ONE),
    feature(139, "gem.dx", "relative x/450 px, nearest gem within 450 px", SIGNED, ZERO),
    feature(140, "gem.dy", "relative y/450 px, nearest gem within 450 px", SIGNED, ZERO),
    feature(141, "altar.damaged", "binary, any living altar below 99% HP", UNIT, ZERO),
    feature(142, "time.phase", "elapsed/match duration", UNIT, SensorMissing::Computed),
    feature(143, "damage.melee_recent", "recently received damage/200 HP", UNIT, ZERO),
    feature(144, "damage.ranged_recent", "recently received damage/200 HP", UNIT, ZERO),
    feature(145, "elite.distance", "nearest elite distance/600 px", UNIT, ONE),
    feature(146, "damage.hazard_recent", "recently received damage/200 HP", UNIT, ZERO),
    feature(147, "poison.remaining", "seconds/5", UNIT, ZERO),
    feature(148, "poison.rate", "DPS/200", UNIT, ZERO),
    feature(149, "projectile.miss_distance", "closest approach distance/160 px", UNIT, ONE),
    feature_group([150, 4, 6], "altar.present", "binary; rank by nearest", UNIT, ZERO),
    feature_group([151, 4, 6], "altar.x", "x/map width", UNIT, ZERO),
    feature_group([152, 4, 6], "altar.y", "y/map height", UNIT, ZERO),
    feature_group([153, 4, 6], "altar.distance", "distance/map diagonal", UNIT, ONE),
    feature_group([154, 4, 6], "altar.hp", "health/max health", UNIT, ZERO),
    feature_group([155, 4, 6], "altar.tier", "tier/16", UNIT, ZERO),
    feature_group([174, 4, 5], "obelisk.present", "binary; rank by nearest", UNIT, ZERO),
    feature_group([175, 4, 5], "obelisk.x", "x/map width", UNIT, ZERO),
    feature_group([176, 4, 5], "obelisk.y", "y/map height", UNIT, ZERO),
    feature_group([177, 4, 5], "obelisk.distance", "distance/map diagonal", UNIT, ONE),
    feature_group([178, 4, 5], "obelisk.active_hp", "health/max health for active live obelisk", UNIT, ZERO),
    feature(194, "rift.present", "binary; first active live obelisk in storage order", UNIT, ZERO),
    feature(195, "rift.timer", "seconds/20", UNIT, ZERO),
    feature(196, "rift.x", "x/map width", UNIT, ZERO),
    feature(197, "rift.y", "y/map height", UNIT, ZERO),
    feature(198, "rift.distance", "distance/map diagonal", UNIT, ONE),
    feature_group([199, 6, 1], "altar.pair_distance", "distance/map diagonal, upper triangle (01,02,03,12,13,23)", UNIT, ONE),
    feature_group([205, 16, 1], "altar_to_obelisk.distance", "distance/map diagonal, altar-major 4x4", UNIT, ONE),
    feature_group([221, 6, 1], "obelisk.pair_distance", "distance/map diagonal, upper triangle (01,02,03,12,13,23)", UNIT, ONE),
    feature_group([227, 4, 1], "altar_to_rift.distance", "distance/map diagonal, per altar rank", UNIT, ONE),
    feature_group([231, 4, 2], "altar_to_neighbor.distance", "distance/map diagonal to closest different altar", UNIT, ONE),
    feature_group([232, 4, 2], "altar_to_obelisk.nearest_distance", "distance/map diagonal to closest obelisk", UNIT, ONE),
    feature_group([239, 4, 4], "ally.dx", "relative x/map width; first four candidates sorted by distance", SIGNED, ZERO),
    feature_group([240, 4, 4], "ally.dy", "relative y/map height", SIGNED, ZERO),
    feature_group([241, 4, 4], "ally.hp", "health/max health", UNIT, ZERO),
    feature_group([242, 4, 4], "ally.status", "1 alive; -1 downed or absent; fractional revival toward -0.1", SIGNED, SensorMissing::Constant(-1.0)),
    feature(255, "arena.live_altars", "count/12", UNIT, ZERO),
    feature(256, "arena.active_obelisks", "count/4", UNIT, ZERO),
    feature(257, "facing.x", "clamped facing component", SIGNED, SensorMissing::Computed),
    feature(258, "facing.y", "clamped facing component", SIGNED, SensorMissing::Computed),
    feature(259, "arena.mean_altar_distance", "mean pairwise altar distance/map diagonal", UNIT, ONE),
];

pub const DIRECTOR_SENSOR_FEATURES: &[SensorFeature] = &[
    feature(0, "focus.x", "x/map width", UNIT, SensorMissing::Computed),
    feature(1, "focus.y", "y/map height", UNIT, SensorMissing::Computed),
    feature(2, "focus.edge_distance", "nearest map edge distance/(map width/2)", UNIT, SensorMissing::Computed),
    feature(3, "focus.vx", "x velocity/300 px/s", SIGNED, SensorMissing::Computed),
    feature(4, "focus.vy", "y velocity/300 px/s", SIGNED, SensorMissing::Computed),
    feature(5, "focus.speed", "speed/300 px/s", Some((0.0, 1.5)), SensorMissing::Computed),
    feature(6, "primary.armor", "armor/(armor+30); primary even when focus moves", None, SensorMissing::Computed),
    feature(7, "focus.max_hp", "max HP/(max HP+1500)", UNIT, SensorMissing::Computed),
    feature(8, "focus.level", "level/(level+50)", UNIT, SensorMissing::Computed),
    feature(9, "focus.hp", "health/max health", UNIT, ZERO),
    feature(10, "focus.max_hp_legacy", "max HP/(max HP+1500), duplicate of slot 7", UNIT, SensorMissing::Computed),
    feature(11, "focus.level_legacy", "level/(level+50), duplicate of slot 8", UNIT, SensorMissing::Computed),
    feature(12, "focus.xp", "current XP/required XP", UNIT, SensorMissing::Computed),
    feature(13, "focus.xp_required", "required XP/500", Some((0.05, 5.0)), SensorMissing::Computed),
    feature(14, "focus.invulnerable", "binary", UNIT, ZERO),
    feature(15, "focus.dash_ready", "binary", UNIT, ZERO),
    feature(16, "focus.stationary", "binary for 1.2 s stillness without primary damage cooldown", UNIT, ZERO),
    feature(17, "focus.poisoned", "binary", UNIT, ZERO),
    feature(18, "altar.count", "living altars/10", UNIT, ZERO),
    feature_group([19, 4, 5], "altar.present", "binary; rank by nearest to focus", UNIT, ZERO),
    feature_group([20, 4, 5], "altar.dx", "x offset to focus/map width", SIGNED, ZERO),
    feature_group([21, 4, 5], "altar.dy", "y offset to focus/map height", SIGNED, ZERO),
    feature_group([22, 4, 5], "altar.distance", "distance/max(map width, map height)", UNIT, ONE),
    feature_group([23, 4, 5], "altar.hp", "health/max health", UNIT, ZERO),
    feature(39, "economy.points", "points/(points+1000)", UNIT, ZERO),
    feature(40, "economy.income", "rate/(rate+50)", UNIT, ZERO),
    feature(41, "economy.altar_cooldown", "seconds/60", UNIT, ZERO),
    feature(42, "economy.fury", "grade/(grade+10)", UNIT, ZERO),
    feature(43, "economy.carapace", "grade/(grade+10)", UNIT, ZERO),
    feature(44, "economy.pestilence", "grade/(grade+10)", UNIT, ZERO),
    feature(45, "economy.spent", "points/(points+50000)", UNIT, ZERO),
    feature(46, "army.count", "count/(count+200), regular live tiers 1..16", UNIT, ZERO),
    feature(47, "time.phase", "elapsed/match duration", UNIT, SensorMissing::Computed),
    feature_group([48, 16, 1], "army.tier_count", "live count/(three squads), tiers 1..16", Some((0.0, 2.5)), ZERO),
    feature_group([64, 16, 1], "army.cell", "4x4 row-major, relative 200 px cells, sum(1+tier/4)/8", Some((0.0, 1.5)), ZERO),
    feature(80, "army.count_linear", "live regular mob count/500", Some((0.0, 2.0)), ZERO),
    feature(81, "army.centroid_dx", "x offset to focus/800 px", Some((-1.5, 1.5)), ZERO),
    feature(82, "army.centroid_dy", "y offset to focus/800 px", Some((-1.5, 1.5)), ZERO),
    feature(83, "army.distance_stddev", "distance standard deviation/800 px", Some((0.0, 1.5)), ZERO),
    feature(84, "army.nearest", "distance/1000 px", Some((0.0, 1.5)), SensorMissing::Constant(1.5)),
    feature(85, "army.near_focus_fraction", "regular live mobs within 250 px/regular army count", UNIT, ZERO),
    feature(86, "army.mean_hp", "mean HP fraction", UNIT, ZERO),
    feature(87, "army.power", "tier-weighted HP power/300", Some((0.0, 2.0)), ZERO),
    feature(88, "primary.weapon_levels", "summed levels/40", Some((0.0, 2.0)), ZERO),
    feature(89, "primary.weapon_count", "count/8", Some((0.0, 1.5)), ZERO),
    feature(90, "primary.evolved_count", "count/8", UNIT, ZERO),
    feature_group([91, 5, 1], "primary.top_weapon_level", "ranked levels/8 from first eight weapon slots", Some((0.0, 1.5)), ZERO),
    feature(96, "primary.mean_weapon_level", "mean level/8", Some((0.0, 1.5)), ZERO),
    feature(97, "primary.fire_weapon_levels", "summed levels/20", Some((0.0, 1.5)), ZERO),
    feature(98, "primary.ice_weapon_levels", "summed levels/20", Some((0.0, 1.5)), ZERO),
    feature(99, "primary.poison_weapon_levels", "summed levels/20", Some((0.0, 1.5)), ZERO),
    feature(100, "primary.holy_weapon_levels", "summed levels/20", Some((0.0, 1.5)), ZERO),
    feature(101, "primary.physical_weapon_levels", "summed levels/20", Some((0.0, 1.5)), ZERO),
    feature(102, "primary.true_weapon_levels", "summed levels/20", Some((0.0, 1.5)), ZERO),
    feature(103, "primary.archetype_coverage", "represented archetypes/6", UNIT, ZERO),
    feature(104, "primary.passive_count", "count/8", Some((0.0, 1.5)), ZERO),
    feature(105, "primary.passive_levels", "summed levels/20", Some((0.0, 2.0)), ZERO),
    feature(106, "primary.defense_levels", "summed levels/12", Some((0.0, 2.0)), ZERO),
    feature(107, "primary.offense_levels", "summed levels/16", Some((0.0, 2.0)), ZERO),
    feature(108, "primary.utility_levels", "summed levels/12", Some((0.0, 2.0)), ZERO),
    feature(109, "primary.max_passive_level", "level/5", Some((0.0, 1.5)), ZERO),
    feature(110, "primary.mean_passive_level", "mean level/5", Some((0.0, 1.5)), ZERO),
    feature(111, "primary.evolution_pairs", "pair count/8", UNIT, ZERO),
    feature(112, "budget.affordable_tiers", "count/16; unlock, price and cooldown", UNIT, ZERO),
    feature(113, "budget.best_affordable_tier", "tier/16", UNIT, ZERO),
    feature(114, "primary.meditating", "binary for no damage cooldown and 2s stillness", UNIT, ZERO),
    feature(115, "arena.active_obelisk_count", "active live obelisks/4", None, ZERO),
    feature(116, "economy.wall_ready", "binary; defaults to ready if no Director", UNIT, ONE),
    feature(117, "primary.recent_damage", "recent damage/500 HP", UNIT, ZERO),
    feature(118, "army.ranged_fraction", "count/regular army count", UNIT, ZERO),
    feature(119, "army.near_altar_fraction", "within 250 px of nearest altar/regular army count", UNIT, ZERO),
    feature(120, "altar.damaged_fraction", "damaged living altars/living altars", UNIT, ZERO),
    feature(121, "economy.base_altar_ready", "binary for base altar cooldown and cost", UNIT, ZERO),
    feature(122, "economy.time_since_spawn", "seconds/10; defaults to ten seconds if no Director", UNIT, ONE),
    feature(123, "budget.next_unlock", "spending toward first locked tier; 1 if all unlocked", UNIT, SensorMissing::Computed),
    feature(124, "economy.total_grades", "sum of grades/60", UNIT, ZERO),
    feature(125, "primary.damage_received", "cumulative damage/(cumulative damage+5000)", UNIT, ZERO),
    feature(126, "primary.poison_rate", "DPS/(DPS+50)", UNIT, ZERO),
    feature(127, "economy.income_progress", "seconds/2", UNIT, ZERO),
    feature(128, "pressure.nearby_candidates", "live broad-phase candidates (including heroes) for 250 px query/100", UNIT, ZERO),
    feature(129, "target.nearest_altar", "distance/map diagonal", UNIT, ONE),
    feature(130, "target.map_center", "distance/map diagonal", UNIT, SensorMissing::Computed),
    feature(131, "economy.spent_linear", "points/100000", UNIT, ZERO),
    feature_group([132, 6, 1], "primary.archetype_present", "binary by archetype index", UNIT, ZERO),
    feature(138, "altar.valid_slot_fraction", "count/25", UNIT, ZERO),
    feature(139, "coop.team_size", "player count/8", UNIT, SensorMissing::Computed),
    feature(140, "coop.living_fraction", "living players/player count", UNIT, ZERO),
    feature(141, "coop.mean_hp", "mean health fraction of living players", UNIT, ZERO),
    feature(142, "coop.lowest_hp", "minimum health fraction of living players", UNIT, ZERO),
    feature(143, "coop.centroid_dx", "x offset of living centroid to focus/map width", SIGNED, ZERO),
    feature(144, "coop.centroid_dy", "y offset of living centroid to focus/map height", SIGNED, ZERO),
    feature_group([145, 8, 4], "coop.player.dx", "x offset to focus/map width; primary then stored coop slots", SIGNED, SensorMissing::MapOrigin),
    feature_group([146, 8, 4], "coop.player.dy", "y offset to focus/map height", SIGNED, SensorMissing::MapOrigin),
    feature_group([147, 8, 4], "coop.player.hp", "health/max health", UNIT, ZERO),
    feature_group([148, 8, 4], "coop.player.alive", "binary", UNIT, ZERO),
];

/// Expand the strided registry in the exact order consumed by both networks.
pub fn sensor_schema_json() -> serde_json::Value {
    use crate::core::time::{BossDecisionInterval, MatchRules, SIM_TICKS_PER_SECOND};
    use serde_json::json;

    #[derive(serde::Serialize)]
    struct Saturation {
        kind: &'static str,
        lower: Option<f32>,
        upper: Option<f32>,
    }

    #[derive(serde::Serialize)]
    struct Slot {
        index: usize,
        key: &'static str,
        member: usize,
        encoding: &'static str,
        range: Option<(f32, f32)>,
        missing: SensorMissing,
        saturation: Saturation,
    }

    fn slots(features: &[SensorFeature], boss: bool) -> Vec<Slot> {
        let mut output = Vec::new();
        for feature in features {
            let clamped = if boss {
                matches!(feature.start,
                    0 | 25 | 50 | 100 | 116 | 119 | 121 | 123 | 126 | 130..=134 | 136..=140
                    | 142..=149 | 151..=155 | 175..=178 | 195..=232 | 239..=241 | 255..=259
                )
            } else {
                matches!(feature.start,
                    0..=5 | 9 | 12..=13 | 18 | 20..=23 | 41 | 46..=113 | 117..=120
                    | 122..=124 | 127..=128 | 130..=131 | 138..=140 | 143..=147
                )
            };
            let (lower, upper) = match feature.range {
                Some((lo, hi)) => (Some(lo), Some(hi)),
                None if !boss && feature.start == 115 => (Some(0.0), None),
                None => (None, None),
            };
            for (member, index) in feature.indices().enumerate() {
                output.push(Slot {
                    index,
                    key: feature.key,
                    member,
                    encoding: feature.encoding,
                    range: feature.range,
                    missing: feature.missing,
                    saturation: Saturation {
                        kind: if clamped { "clamp" } else { "semantic" },
                        lower,
                        upper,
                    },
                });
            }
        }
        output.sort_unstable_by_key(|slot| slot.index);
        output
    }

    let tick_ms = 1_000 / SIM_TICKS_PER_SECOND;
    let supported_boss_intervals: Vec<_> = (1..=BossDecisionInterval::DEFAULT.ticks())
        .map(|ticks| json!({
            "ticks": ticks,
            "ms": ticks * tick_ms,
            "hz": f64::from(SIM_TICKS_PER_SECOND) / f64::from(ticks),
        }))
        .collect();
    json!({
        "version": SENSOR_SCHEMA_VERSION,
        "total": TOTAL_SENSOR_SCHEMA_DIM,
        "cadence": {
            "simulation_ticks_per_second": SIM_TICKS_PER_SECOND,
            "simulation_tick_ms": tick_ms,
            "boss": {
                "default_interval_ticks": BossDecisionInterval::DEFAULT.ticks(),
                "default_interval_ms": BossDecisionInterval::DEFAULT.millis(),
                "default_hz": f64::from(SIM_TICKS_PER_SECOND) / f64::from(BossDecisionInterval::DEFAULT.ticks()),
                "training_cli": "--think-ms",
                "rounding": "clamp to supported range, then round the converted seconds to the nearest whole tick",
                "supported_intervals": supported_boss_intervals,
                "sampled": "living neural AI only, before movement after updating that Boss's timers, first uncached decision then at the configured interval of eligible ticks",
            },
            "director": {
                "first_decision_tick": 1,
                "interval_ticks": MatchRules::DIRECTOR_DECISION_TICKS,
                "interval_ms": MatchRules::DIRECTOR_DECISION_TICKS * tick_ms,
                "hz": f64::from(SIM_TICKS_PER_SECOND) / f64::from(MatchRules::DIRECTOR_DECISION_TICKS),
                "sampled": "AI only, after the Director's timers and income and before Boss decisions",
            },
        },
        "saturation_note": "Endpoint occupancy in observed f32 values. An endpoint can come from clipping, a natural boundary, or a missing-value default.",
        "boss": slots(BOSS_SENSOR_FEATURES, true),
        "director": slots(DIRECTOR_SENSOR_FEATURES, false),
    })
}

/// Детерминированный 64-битный FNV-1a digest полной схемы из 437 сенсоров
/// (версия схемы + 260 входов Босса + 177 входов Директора).
pub fn compute_sensor_schema_437_digest(
    boss_obs: &[f32; INPUT_SIZE],
    director_obs: &[f32; DIRECTOR_INPUT_SIZE],
) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;

    let mut feed_bytes = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= b as u64;
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    };

    feed_bytes(&SENSOR_SCHEMA_VERSION.to_le_bytes());
    feed_bytes(&(TOTAL_SENSOR_SCHEMA_DIM as u32).to_le_bytes());

    for &val in boss_obs.iter().chain(director_obs.iter()) {
        let bits = if val == 0.0 { 0.0f32.to_bits() } else { val.to_bits() };
        feed_bytes(&bits.to_le_bytes());
    }

    hash
}

/// Legal slots are shared by the observation and the action mask so the
/// Director never trains against a position rule different from execution.
pub fn director_altar_slot_mask(world: &World) -> [bool; DIRECTOR_ALTAR_SLOT_COUNT] {
    std::array::from_fn(|slot| {
        can_place_blood_altar(
            world,
            crate::ai::neural_net::DirectorBrainNet::altar_slot_position(slot),
        )
    })
}

/// Преобразует тип оружия Босса в фиксированный индекс [0..39]
pub fn weapon_type_to_index(w: WeaponType) -> usize {
    match w {
        WeaponType::WindBlade => 0,
        WeaponType::FireAura => 1,
        WeaponType::ArcaneScepter => 2,
        WeaponType::HolyHammer => 3,
        WeaponType::IceShards => 4,
        WeaponType::PoisonOrbs => 5,
        WeaponType::ExecutionerAxe => 6,
        WeaponType::CelestialBow => 7,
        WeaponType::ThunderOrb => 8,
        WeaponType::BloodDaggers => 9,
        WeaponType::SingularityOrb => 10,
        WeaponType::ChainFrost => 11,
        WeaponType::BrimstoneRay => 12,
        WeaponType::MissileSwarm => 13,
        WeaponType::ChainLightning => 14,
        WeaponType::DivineBell => 15,
        WeaponType::SoulPhantoms => 16,
        WeaponType::AegisOrbiters => 17,
        WeaponType::FallingLuminary => 18,
        WeaponType::VoidRift => 19,
        WeaponType::BladeSquall => 20,
        WeaponType::NetherBlaze => 21,
        WeaponType::DeathRay => 22,
        WeaponType::LightBastion => 23,
        WeaponType::BlizzardStorm => 24,
        WeaponType::ToxicPestilence => 25,
        WeaponType::WhirlwindCleaver => 26,
        WeaponType::StarfallBarrage => 27,
        WeaponType::ThunderstormWrath => 28,
        WeaponType::BloodHarvest => 29,
        WeaponType::EventHorizon => 30,
        WeaponType::AbsoluteZero => 31,
        WeaponType::InfernalCataclysm => 32,
        WeaponType::DoomsdayBarrage => 33,
        WeaponType::StormGodWrath => 34,
        WeaponType::CathedralAura => 35,
        WeaponType::BansheeWail => 36,
        WeaponType::InvincibleBastion => 37,
        WeaponType::ArmageddonStorm => 38,
        WeaponType::SingularityCollapse => 39,
        WeaponType::SacredScriptures => 40,
        WeaponType::FaithBoomerang => 41,
        WeaponType::CursedChalice => 42,
        WeaponType::VampiricAura => 43,
        WeaponType::RunicPrism => 44,
        WeaponType::AbyssalBeam => 45,
        WeaponType::ChronoStasis => 46,
        WeaponType::AstralCloak => 47,
        WeaponType::InfernalLiturgy => 48,
        WeaponType::HeavenlyJudgment => 49,
        WeaponType::BloodDeluge => 50,
        WeaponType::SoulFeast => 51,
        WeaponType::SpatialShatter => 52,
        WeaponType::ApocalypseCascade => 53,
        WeaponType::InfiniteDilation => 54,
        WeaponType::BloodEmperorShroud => 55,
    }
}

/// Преобразует тип пассивки/реликвии Босса в фиксированный индекс [0..34]
pub fn passive_type_to_index(p: PassiveType) -> usize {
    match p {
        PassiveType::SpeedGloves => 0,
        PassiveType::GiantHeart => 1,
        PassiveType::CooldownTome => 2,
        PassiveType::LightArmor => 3,
        PassiveType::FrostRing => 4,
        PassiveType::CorrosiveFlask => 5,
        PassiveType::CrimsonHeartstone => 6,
        PassiveType::EagleScope => 7,
        PassiveType::ChronoHourglass => 8,
        PassiveType::MagnetSphere => 9,
        PassiveType::TeslaCoil => 10,
        PassiveType::FortuneCoin => 11,
        PassiveType::PrismaticFocus => 12,
        PassiveType::TitanAegis => 13,
        PassiveType::RevivalPhylactery => 14,
        PassiveType::ElderMageShard => 15,
        PassiveType::DoomedBlade => 16,
        PassiveType::OccultPrism => 17,
        PassiveType::SolarRelic => 18,
        PassiveType::StaticCore => 19,
        PassiveType::ColossalEye => 20,
        PassiveType::BlessedHeart => 21,
        PassiveType::Pyromaniac => 22,
        PassiveType::SoulHarvester => 23,
        PassiveType::DivinityAura => 24,
        PassiveType::UkuleleResonance => 25,
        PassiveType::FateWeaver => 26,
        PassiveType::CalamityMortar => 27,
        PassiveType::SporeMushroom => 28,
        PassiveType::TwinPrism => 29,
        PassiveType::AbyssalBrazier => 30,
        PassiveType::AbyssalCurseStone => 31,
        PassiveType::MoonDew => 32,
        PassiveType::GoldenSeal => 33,
        PassiveType::TitanBloodArmor => 34,
        PassiveType::FrenzyIchor => 35,
        PassiveType::MartyrVanguard => 36,
    }
}

/// 177-мерный вектор Директора.
///
/// [0..9]     кинематика Босса
/// [9..18]    HP/XP/уровень/действия Босса
/// [18..39]   4 ближайших алтаря (флаг, dx, dy, дистанция, HP)
/// [39..48]   экономика, грейды, время
/// [48..64]   счётчики тиров армии
/// [64..80]   пространственная карта армии 4×4 вокруг Босса
/// [80..88]   агрегаты армии: центр, разброс, ближайший, доля рядом
/// [88..104]  агрегаты арсенала Босса вместо 40 разреженных уровней
/// [104..112] агрегаты пассивок Босса вместо 28 разреженных уровней
/// [112..132] тактические признаки: доступность действий, давление, цели
/// [132..138] присутствие шести семантических архетипов оружия/пассивок
/// [138]       доля свободных слотов для Алтарей Крови
/// [139..145] сводка по живым игрокам коопа
/// [145..177] позиции, здоровье и состояние восьми слотов игроков
pub fn extract_director_observations(world: &World, sim_time: f32) -> [f32; DIRECTOR_INPUT_SIZE] {
    #[cfg(feature = "allocation-profile")]
    let _timing = scope(Section::DirectorSensors);
    let mut obs = [0.0f32; DIRECTOR_INPUT_SIZE];
    let primary = world.bosses.row(0);

    // Динамический выбор главного живого босса-фокуса для позиционирования и армии.
    // Если Босс №1 пал, Директор переключает внимание на живого соратника, а не сканирует труп.
    let (boss_pos, boss_vel, boss_hp_frac, boss_max_hp, boss_level, boss_cur_xp, boss_next_xp, boss_invuln, boss_dash, boss_still, boss_poison) = if primary.boss_health.is_alive() {
        (
            primary.boss_pos,
            primary.boss_vel,
            (primary.boss_health.current / primary.boss_health.max.max(1.0)).clamp(0.0, 1.0),
            primary.boss_health.max,
            primary.boss_inventory.level,
            primary.boss_inventory.current_xp,
            primary.boss_inventory.xp_to_next_level.max(1.0),
            if primary.boss_invulnerable_timer > 0.0 { 1.0 } else { 0.0 },
            if primary.boss_dash_cooldown <= 0.0 { 1.0 } else { 0.0 },
            if primary.boss_still_time >= 1.2 { 1.0 } else { 0.0 },
            if primary.boss_poison_timer > 0.0 { 1.0 } else { 0.0 },
        )
    } else if let Some(alive_player) = world.bosses.others().find(|p| p.boss_health.is_alive()) {
        (
            alive_player.boss_pos,
            alive_player.boss_vel,
            (alive_player.boss_health.current / alive_player.boss_health.max.max(1.0)).clamp(0.0, 1.0),
            alive_player.boss_health.max,
            alive_player.boss_inventory.level,
            alive_player.boss_inventory.current_xp,
            alive_player.boss_inventory.xp_to_next_level.max(1.0),
            if alive_player.boss_invulnerable_timer > 0.0 { 1.0 } else { 0.0 },
            if alive_player.boss_dash_cooldown <= 0.0 { 1.0 } else { 0.0 },
            if alive_player.boss_still_time >= 1.2 { 1.0 } else { 0.0 },
            if alive_player.boss_poison_timer > 0.0 { 1.0 } else { 0.0 },
        )
    } else {
        (
            primary.boss_pos,
            primary.boss_vel,
            0.0,
            primary.boss_health.max,
            primary.boss_inventory.level,
            primary.boss_inventory.current_xp,
            primary.boss_inventory.xp_to_next_level.max(1.0),
            0.0,
            0.0,
            0.0,
            0.0,
        )
    };

    // 1. [0..9] Карта и кинематика Босса
    obs[0] = (boss_pos.x / MAP_WIDTH).clamp(0.0, 1.0);
    obs[1] = (boss_pos.y / MAP_HEIGHT).clamp(0.0, 1.0);
    let dist_to_wall = boss_pos.x.min(MAP_WIDTH - boss_pos.x).min(boss_pos.y).min(MAP_HEIGHT - boss_pos.y);
    obs[2] = (dist_to_wall / (MAP_WIDTH * 0.5)).clamp(0.0, 1.0);
    obs[3] = (boss_vel.x / 300.0).clamp(-1.0, 1.0);
    obs[4] = (boss_vel.y / 300.0).clamp(-1.0, 1.0);
    obs[5] = (boss_vel.length() / 300.0).clamp(0.0, 1.5);
    obs[6] = primary.boss_resistances.flat_armor / (primary.boss_resistances.flat_armor + 30.0);
    obs[7] = boss_max_hp / (boss_max_hp + 1500.0);
    obs[8] = boss_level as f32 / (boss_level as f32 + 50.0);

    // 2. [9..18] HP, XP и действия Босса
    obs[9] = boss_hp_frac;
    obs[10] = boss_max_hp / (boss_max_hp + 1500.0);
    obs[11] = boss_level as f32 / (boss_level as f32 + 50.0);
    obs[12] = (boss_cur_xp / boss_next_xp).clamp(0.0, 1.0);
    obs[13] = (boss_next_xp / 500.0).clamp(0.05, 5.0);
    obs[14] = boss_invuln;
    obs[15] = boss_dash;
    obs[16] = if boss_still >= 1.0 && primary.boss_damage_taken_timer <= 0.0 { 1.0 } else { 0.0 };
    obs[17] = boss_poison;

    // 3. [18..39] Алтари: 4 ближайших (строго алтари, без стен и обелисков)
    let mut nearest: [Option<(usize, f32)>; 4] = [None; 4];
    let mut alive_altars = 0usize;
    let mut under_attack = 0usize;
    let mut closest_altar_pos = Vec2::ZERO;
    let mut closest_altar_dist_sq = f32::MAX;

    let structures = &world.structures;
    for idx in structures.living_altar_slots() {
        alive_altars += 1;
        let hp = &structures.health[idx];
        if hp.current < hp.max * 0.99 {
            under_attack += 1;
        }
        let pos = structures.pos[idx];
        let d_sq = pos.distance_squared(boss_pos);
        if d_sq < closest_altar_dist_sq {
            closest_altar_dist_sq = d_sq;
            closest_altar_pos = pos;
        }

        for slot in 0..4 {
            let replace = match nearest[slot] {
                None => true,
                Some((_, best_d)) => d_sq < best_d,
            };
            if replace {
                for k in (slot + 1..4).rev() {
                    nearest[k] = nearest[k - 1];
                }
                nearest[slot] = Some((idx, d_sq));
                break;
            }
        }
    }

    obs[18] = (alive_altars as f32 / 10.0).clamp(0.0, 1.0);
    for i in 0..4 {
        let base = 19 + i * 5;
        if let Some((idx, _)) = nearest[i] {
            obs[base] = 1.0;
            let diff = structures.pos[idx] - boss_pos;
            let hp = &structures.health[idx];
            obs[base + 1] = (diff.x / MAP_WIDTH).clamp(-1.0, 1.0);
            obs[base + 2] = (diff.y / MAP_HEIGHT).clamp(-1.0, 1.0);
            obs[base + 3] = (diff.length() / MAP_WIDTH.max(MAP_HEIGHT)).clamp(0.0, 1.0);
            obs[base + 4] = (hp.current / hp.max.max(1.0)).clamp(0.0, 1.0);
        } else {
            obs[base + 3] = 1.0;
        }
    }

    // 4. [39..48] Экономика и статус матча
    let mut director_points = 0.0;
    let mut director_spent = 0.0;
    let mut altar_ready = false;
    let mut time_since_spawn = 10.0;
    let mut grade_fury = 0u32;
    let mut grade_carapace = 0u32;
    let mut grade_pestilence = 0u32;
    let mut squad_cooldowns = [0.0f32; 16];

    if let Some(dir) = world.directors.first() {
        obs[39] = dir.points / (dir.points + 1000.0);
        obs[40] = dir.income_rate / (dir.income_rate + 50.0);
        obs[41] = (dir.altar_cooldown / 60.0).clamp(0.0, 1.0);
        obs[42] = dir.grade_fury as f32 / (dir.grade_fury as f32 + 10.0);
        obs[43] = dir.grade_carapace as f32 / (dir.grade_carapace as f32 + 10.0);
        obs[44] = dir.grade_pestilence as f32 / (dir.grade_pestilence as f32 + 10.0);
        obs[45] = dir.total_points_spent / (dir.total_points_spent + 50000.0);

        director_points = dir.points;
        director_spent = dir.total_points_spent;
        altar_ready = dir.altar_cooldown <= 0.0 && dir.points >= BLOOD_ALTAR_COST;
        time_since_spawn = dir.time_since_last_spawn;
        grade_fury = dir.grade_fury;
        grade_carapace = dir.grade_carapace;
        grade_pestilence = dir.grade_pestilence;
        squad_cooldowns = dir.squad_cooldowns;
    }
    // 5-6. [48..88] Армия: тиры + пространственная карта 4×4 + агрегаты
    let mut tier_counts = [0usize; 16];
    let mut army_grid = [[0.0f32; 4]; 4];
    let mut total_mobs = 0usize;
    let mut ranged_mobs = 0usize;
    let mut centroid = Vec2::ZERO;
    let mut sum_dist = 0.0f32;
    let mut sum_dist_sq = 0.0f32;
    let mut nearest_mob_dist_sq = f32::MAX;
    let mut near_boss = 0usize;
    let mut near_altar = 0usize;
    let mut hp_sum = 0.0f32;
    let mut power = 0.0f32;

    const ARMY_HALF: f32 = 400.0;
    const ARMY_CELL: f32 = 200.0;

    let visible = world.mobs.visible();
    let mob_health = visible.health();
    let mob_positions = visible.positions();
    for (slot, (&tier, health)) in visible.tiers().iter().zip(mob_health).enumerate() {
        if !health.is_alive() || !(1..=16).contains(&tier) {
            continue;
        }
        total_mobs += 1;
        if crate::content::mobs::is_ranged_tier(tier) {
            ranged_mobs += 1;
        }
        tier_counts[(tier - 1) as usize] += 1;

        let pos = mob_positions[slot];
        let diff = pos - boss_pos;
        let dist = diff.length();
        centroid += pos;
        sum_dist += dist;
        sum_dist_sq += dist * dist;
        nearest_mob_dist_sq = nearest_mob_dist_sq.min(dist * dist);
        if dist <= 250.0 {
            near_boss += 1;
        }
        if closest_altar_dist_sq < f32::MAX && pos.distance_squared(closest_altar_pos) <= 250.0 * 250.0 {
            near_altar += 1;
        }

        let hp_frac = (health.current / health.max.max(1.0)).clamp(0.0, 1.0);
        hp_sum += hp_frac;
        power += tier as f32 * (0.5 + hp_frac * 0.5);

        if diff.x.abs() < ARMY_HALF && diff.y.abs() < ARMY_HALF {
            let c = ((diff.x + ARMY_HALF) / ARMY_CELL).floor().clamp(0.0, 3.0) as usize;
            let r = ((diff.y + ARMY_HALF) / ARMY_CELL).floor().clamp(0.0, 3.0) as usize;
            army_grid[r][c] += 1.0 + tier as f32 * 0.25;
        }
    }

    obs[46] = (total_mobs as f32 / (total_mobs as f32 + 200.0)).clamp(0.0, 1.0);
    let match_cap = world.match_rules.cap_seconds();
    obs[47] = (sim_time / match_cap).clamp(0.0, 1.0);

    for i in 0..16 {
        let config = crate::content::mobs::get_squad_config((i + 1) as u8);
        let expected = (config.count as f32 * 3.0).max(1.0);
        obs[48 + i] = (tier_counts[i] as f32 / expected).clamp(0.0, 2.5);
    }

    let mut idx = 64usize;
    for r in 0..4 {
        for c in 0..4 {
            obs[idx] = (army_grid[r][c] / 8.0).clamp(0.0, 1.5);
            idx += 1;
        }
    }

    let inv = if total_mobs > 0 { 1.0 / total_mobs as f32 } else { 0.0 };
    let centroid = if total_mobs > 0 { centroid * inv } else { boss_pos };
    let mean_dist = sum_dist * inv;
    let variance = (sum_dist_sq * inv - mean_dist * mean_dist).max(0.0);

    obs[80] = (total_mobs as f32 / 500.0).clamp(0.0, 2.0);
    obs[81] = ((centroid.x - boss_pos.x) / 800.0).clamp(-1.5, 1.5);
    obs[82] = ((centroid.y - boss_pos.y) / 800.0).clamp(-1.5, 1.5);
    obs[83] = (variance.sqrt() / 800.0).clamp(0.0, 1.5);
    obs[84] = if nearest_mob_dist_sq.is_finite() {
        (nearest_mob_dist_sq.sqrt() / 1000.0).clamp(0.0, 1.5)
    } else {
        1.5
    };
    obs[85] = (near_boss as f32 * inv).clamp(0.0, 1.0);
    obs[86] = (hp_sum * inv).clamp(0.0, 1.0);
    obs[87] = (power / 300.0).clamp(0.0, 2.0);

    // 7. [88..104] Агрегаты арсенала Босса (вместо 40 разреженных уровней)
    let mut total_weapon_levels = 0.0f32;
    let mut weapon_count = 0usize;
    let mut evolved_count = 0usize;
    let mut levels = [0.0f32; 8];
    let mut type_levels = [0.0f32; 5]; // Physical, Fire, Ice, Poison, Holy
    let mut true_levels = 0.0f32;
    let mut archetype_counts = [0usize; 6];

    for w in &primary.boss_inventory.weapons {
        weapon_count += 1;
        total_weapon_levels += w.level as f32;
        if w.is_evolved {
            evolved_count += 1;
        }
        if weapon_count <= levels.len() {
            levels[weapon_count - 1] = w.level as f32;
        }

        let def = crate::content::weapons::get_weapon_def(w.kind);
        let v = w.level as f32;
        match def.damage_type {
            crate::ecs::components::combat::DamageType::Physical => type_levels[0] += v,
            crate::ecs::components::combat::DamageType::Fire => type_levels[1] += v,
            crate::ecs::components::combat::DamageType::Ice => type_levels[2] += v,
            crate::ecs::components::combat::DamageType::Poison => type_levels[3] += v,
            crate::ecs::components::combat::DamageType::Holy => type_levels[4] += v,
            crate::ecs::components::combat::DamageType::True => true_levels += v,
        }
        for &archetype in crate::ai::models::weapon_archetypes(w.kind) {
            archetype_counts[archetype] += 1;
        }
    }
    for p in &primary.boss_inventory.passives {
        for &archetype in crate::ai::models::passive_archetypes(p.kind) {
            archetype_counts[archetype] += 1;
        }
    }

    if weapon_count > 0 {
        let sort_len = weapon_count.min(levels.len());
        levels[..sort_len]
            .sort_unstable_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    }
    let avg_weapon_level = if weapon_count > 0 {
        total_weapon_levels / weapon_count as f32
    } else {
        0.0
    };

    obs[88] = (total_weapon_levels / 40.0).clamp(0.0, 2.0);
    obs[89] = (weapon_count as f32 / 8.0).clamp(0.0, 1.5);
    obs[90] = (evolved_count as f32 / 8.0).clamp(0.0, 1.0);
    for i in 0..5 {
        obs[91 + i] = (levels[i] / 8.0).clamp(0.0, 1.5);
    }
    obs[96] = (avg_weapon_level / 8.0).clamp(0.0, 1.5);
    obs[97] = (type_levels[1] / 20.0).clamp(0.0, 1.5); // Fire
    obs[98] = (type_levels[2] / 20.0).clamp(0.0, 1.5); // Ice
    obs[99] = (type_levels[3] / 20.0).clamp(0.0, 1.5); // Poison
    obs[100] = (type_levels[4] / 20.0).clamp(0.0, 1.5); // Holy
    obs[101] = (type_levels[0] / 20.0).clamp(0.0, 1.5); // Physical
    obs[102] = (true_levels / 20.0).clamp(0.0, 1.5);
    obs[103] = (archetype_counts.iter().filter(|&&count| count > 0).count() as f32 / 6.0)
        .clamp(0.0, 1.0);
    for (i, count) in archetype_counts.iter().enumerate() {
        obs[132 + i] = if *count > 0 { 1.0 } else { 0.0 };
    }

    // 8. [104..112] Агрегаты пассивок
    let mut passive_count = 0usize;
    let mut passive_total = 0.0f32;
    let mut passive_top = 0.0f32;
    let mut def_levels = 0.0f32;
    let mut off_levels = 0.0f32;
    let mut util_levels = 0.0f32;
    let mut evolution_pairs = 0usize;

    for p in &primary.boss_inventory.passives {
        passive_count += 1;
        let lvl = p.level as f32;
        passive_total += lvl;
        passive_top = passive_top.max(lvl);
        match p.kind {
            PassiveType::GiantHeart
            | PassiveType::LightArmor
            | PassiveType::TitanAegis
            | PassiveType::RevivalPhylactery
            | PassiveType::BlessedHeart
            | PassiveType::SporeMushroom
            | PassiveType::CrimsonHeartstone => def_levels += lvl,
            PassiveType::PrismaticFocus
            | PassiveType::ElderMageShard
            | PassiveType::DoomedBlade
            | PassiveType::Pyromaniac
            | PassiveType::SolarRelic
            | PassiveType::StaticCore
            | PassiveType::ColossalEye
            | PassiveType::SoulHarvester
            | PassiveType::CalamityMortar
            | PassiveType::TeslaCoil
            | PassiveType::UkuleleResonance => off_levels += lvl,
            _ => util_levels += lvl,
        }
    }
    for weapon in &primary.boss_inventory.weapons {
        if let Some(needed_passive) =
            crate::ecs::components::inventory::BossInventory::get_evolution_passive_for_weapon(
                weapon.kind,
            )
        {
            if primary.boss_inventory.passives.iter().any(|p| p.kind == needed_passive) {
                evolution_pairs += 1;
            }
        }
    }
    let avg_passive = if passive_count > 0 {
        passive_total / passive_count as f32
    } else {
        0.0
    };

    obs[104] = (passive_count as f32 / 8.0).clamp(0.0, 1.5);
    obs[105] = (passive_total / 20.0).clamp(0.0, 2.0);
    obs[106] = (def_levels / 12.0).clamp(0.0, 2.0);
    obs[107] = (off_levels / 16.0).clamp(0.0, 2.0);
    obs[108] = (util_levels / 12.0).clamp(0.0, 2.0);
    obs[109] = (passive_top / 5.0).clamp(0.0, 1.5);
    obs[110] = (avg_passive / 5.0).clamp(0.0, 1.5);
    obs[111] = (evolution_pairs as f32 / 8.0).clamp(0.0, 1.0);

    // 9. [112..132] Тактика: доступность, давление, цели
    let mut affordable_count = 0usize;
    let mut best_affordable_tier = 0usize;
    for tier in 1..=16u8 {
        let config = crate::content::mobs::get_squad_config(tier);
        let unlocked = director_spent >= config.unlock_spent_threshold;
        let cooldown_ok = squad_cooldowns[(tier - 1) as usize] <= 0.0;
        if unlocked && director_points >= config.cost && cooldown_ok {
            affordable_count += 1;
            best_affordable_tier = tier as usize;
        }
    }

    let mut next_unlock_progress = 1.0f32;
    for tier in 1..=16u8 {
        let config = crate::content::mobs::get_squad_config(tier);
        if director_spent < config.unlock_spent_threshold {
            next_unlock_progress = (director_spent / config.unlock_spent_threshold.max(1.0)).clamp(0.0, 1.0);
            break;
        }
    }

    // This sensor counts live broad-phase members, not geometric circle hits.
    let mobs_within_250 = with_grid_buffer(|nearby_buf| {
        world.spatial_grid.query_nearby_into(boss_pos, 250.0, nearby_buf);
        nearby_buf.iter().filter(|&&slot| {
            mob_health.get(slot).is_some_and(|health| health.is_alive())
        }).count()
    });

    let map_diag = (MAP_WIDTH * MAP_WIDTH + MAP_HEIGHT * MAP_HEIGHT).sqrt();
    let boss_to_altar = if closest_altar_dist_sq < f32::MAX {
        closest_altar_dist_sq.sqrt() / map_diag
    } else {
        1.0
    };
    let boss_to_center = boss_pos.distance(Vec2::new(MAP_WIDTH * 0.5, MAP_HEIGHT * 0.5)) / map_diag;
    let recent_damage = primary.boss_inventory.damage_stats.melee_recent
        + primary.boss_inventory.damage_stats.ranged_recent
        + primary.boss_inventory.damage_stats.hazard_recent;

    obs[112] = (affordable_count as f32 / 16.0).clamp(0.0, 1.0);
    obs[113] = (best_affordable_tier as f32 / 16.0).clamp(0.0, 1.0);
    // 114: признак медитации Босса (цель для прерывания)
    obs[114] = if primary.boss_still_time >= 2.0 && primary.boss_damage_taken_timer <= 0.0 { 1.0 } else { 0.0 };
    // 115: число активных обелисков
    let structures = &world.structures;
    obs[115] = structures.structure_type.iter().enumerate().filter(|&(slot, &kind)| {
        kind == crate::content::structures::STRUCTURE_OBELISK
            && structures.is_active[slot]
            && structures.health[slot].is_alive()
    }).count() as f32 / 4.0;
    // 116: готовность стены Директора
    obs[116] = if world.directors.first().map_or(0.0, |d| d.wall_cooldown) <= 0.0 { 1.0 } else { 0.0 };
    obs[117] = (recent_damage / 500.0).clamp(0.0, 1.0);
    // 118: доля стрелков (дальнобойных) в армии
    obs[118] = (ranged_mobs as f32 * inv).clamp(0.0, 1.0);
    obs[119] = (near_altar as f32 * inv).clamp(0.0, 1.0);
    obs[120] = if alive_altars > 0 {
        (under_attack as f32 / alive_altars as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    obs[121] = if altar_ready { 1.0 } else { 0.0 };
    obs[122] = (time_since_spawn / 10.0).clamp(0.0, 1.0);
    obs[123] = next_unlock_progress;
    obs[124] = ((grade_fury + grade_carapace + grade_pestilence) as f32 / 60.0).clamp(0.0, 1.0);
    // 125: накопленный урон по боссу за раунд
    let total_boss_dmg = primary.boss_inventory.damage_stats.melee_total
        + primary.boss_inventory.damage_stats.ranged_total
        + primary.boss_inventory.damage_stats.hazard_total;
    obs[125] = total_boss_dmg / (total_boss_dmg + 5000.0);
    // 126: DPS яда по боссу
    obs[126] = primary.boss_poison_dps / (primary.boss_poison_dps + 50.0);
    // Таймер до следующего тика начисления дохода душ (раз в 2.0 секунды)
    obs[127] = (world.directors.first().map_or(0.0, |d| d.income_timer / 2.0)).clamp(0.0, 1.0);
    obs[128] = (mobs_within_250 as f32 / 100.0).clamp(0.0, 1.0);
    obs[129] = boss_to_altar;
    obs[130] = boss_to_center.clamp(0.0, 1.0);
    obs[131] = (director_spent / 100000.0).clamp(0.0, 1.0);
    let valid_altar_slots = director_altar_slot_mask(world);
    obs[138] = (valid_altar_slots.iter().filter(|&&valid| valid).count() as f32
        / DIRECTOR_ALTAR_SLOT_COUNT as f32)
        .clamp(0.0, 1.0);

    let mut total_hp = 0.0f32;
    let mut lowest_hp = 1.0f32;
    let mut living_players = 0usize;
    let mut centroid = Vec2::ZERO;
    for player in world.bosses.iter().filter(|player| player.boss_health.is_alive()) {
        let hp = (player.boss_health.current / player.boss_health.max.max(1.0)).clamp(0.0, 1.0);
        total_hp += hp;
        lowest_hp = lowest_hp.min(hp);
        living_players += 1;
        centroid += player.boss_pos;
    }
    obs[139] = (world.boss_player_count() as f32 / 8.0).clamp(0.0, 1.0);
    obs[140] = (living_players as f32 / world.boss_player_count().max(1) as f32).clamp(0.0, 1.0);
    obs[141] = if living_players > 0 { total_hp / living_players as f32 } else { 0.0 };
    obs[142] = if living_players > 0 { lowest_hp } else { 0.0 };
    let centroid = if living_players > 0 { centroid / living_players as f32 } else { boss_pos };
    obs[143] = ((centroid.x - boss_pos.x) / MAP_WIDTH).clamp(-1.0, 1.0);
    obs[144] = ((centroid.y - boss_pos.y) / MAP_HEIGHT).clamp(-1.0, 1.0);

    // Индивидуальные позиции/состояния команды на стеке без динамических аллокаций
    let mut team: [(Vec2, f32, bool); 8] = [(Vec2::ZERO, 0.0, false); 8];
    for (slot, player) in team.iter_mut().zip(world.bosses.iter()) {
        let hp = (player.boss_health.current / player.boss_health.max.max(1.0)).clamp(0.0, 1.0);
        *slot = (player.boss_pos, hp, player.boss_health.is_alive());
    }
    for (slot, (pos, hp, alive)) in team.iter().enumerate() {
        let base = 145 + slot * 4;
        obs[base] = ((pos.x - boss_pos.x) / MAP_WIDTH).clamp(-1.0, 1.0);
        obs[base + 1] = ((pos.y - boss_pos.y) / MAP_HEIGHT).clamp(-1.0, 1.0);
        obs[base + 2] = *hp;
        obs[base + 3] = if *alive { 1.0 } else { 0.0 };
    }

    #[cfg(feature = "sensor-ablation")]
    let obs = super::sensor_ablation_features::apply_director_variant(world, obs);
    obs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::components::combat::Health;
    use crate::ecs::world::{MobEntity, StructureEntity};

    fn check_features(features: &[SensorFeature], observations: &[f32]) {
        let mut seen = vec![false; observations.len()];
        let mut seen_keys = std::collections::HashSet::new();
        for feature in features {
            assert!(seen_keys.insert(feature.key), "duplicate key {}", feature.key);
            assert!(feature.count > 0 && feature.stride > 0 && !feature.encoding.is_empty());
            for index in feature.indices() {
                assert!(!seen[index], "duplicate index {index}");
                seen[index] = true;
                let observed = observations[index];
                assert!(observed.is_finite(), "{}[{index}] = {observed}", feature.key);
                if let Some((min, max)) = feature.range {
                    assert!((min..=max).contains(&observed), "{}[{index}] = {observed} outside {min}..={max}", feature.key);
                    if let SensorMissing::Constant(value) = feature.missing {
                        assert!((min..=max).contains(&value), "{} missing value", feature.key);
                    }
                }
            }
        }
        assert!(seen.into_iter().all(|present| present), "schema omitted an input");
    }

    #[test]
    fn schema_covers_every_input_in_empty_worlds_at_map_edges() {
        let mut world = World::new();
        world.structures.clear();
        world.directors.clear();
        for pos in [Vec2::ZERO, Vec2::new(MAP_WIDTH, MAP_HEIGHT)] {
            world.bosses.boss_pos[0] = pos;
            let boss = extract_boss_observations(&world, 0);
            let director = extract_director_observations(&world, 0.0);
            check_features(BOSS_SENSOR_FEATURES, &boss);
            check_features(DIRECTOR_SENSOR_FEATURES, &director);
            assert_eq!(boss[138], 1.0, "missing magnet travel time");
            assert_eq!(boss[153], 1.0, "missing altar distance");
            assert_eq!(boss[242], -1.0, "missing ally status");
            assert_eq!(director[129], 1.0, "missing target altar");
            assert_eq!(director[149], -director[0], "missing coop slot x relative to focus");
            assert_eq!(director[150], -director[1], "missing coop slot y relative to focus");
        }
    }

    #[test]
    fn exported_schema_preserves_observation_order() {
        let schema = sensor_schema_json();
        assert_eq!(schema["version"], SENSOR_SCHEMA_VERSION);
        assert_eq!(schema["total"], TOTAL_SENSOR_SCHEMA_DIM);
        assert_eq!(schema["cadence"]["simulation_ticks_per_second"], crate::core::time::SIM_TICKS_PER_SECOND);
        assert_eq!(schema["cadence"]["boss"]["default_interval_ms"], 200);
        assert_eq!(schema["cadence"]["boss"]["default_hz"], 5.0);
        assert_eq!(schema["cadence"]["director"]["interval_ticks"], crate::core::time::MatchRules::DIRECTOR_DECISION_TICKS);
        assert_eq!(schema["cadence"]["director"]["hz"], 2.5);
        assert_eq!(
            schema["cadence"]["boss"]["supported_intervals"].as_array().unwrap().iter()
                .map(|interval| interval["ms"].as_u64().unwrap()).collect::<Vec<_>>(),
            [50, 100, 150, 200],
        );
        for (role, dimension) in [("boss", BOSS_OBS_SIZE), ("director", DIRECTOR_INPUT_SIZE)] {
            let slots = schema[role].as_array().unwrap();
            assert_eq!(slots.len(), dimension);
            for (index, slot) in slots.iter().enumerate() {
                assert_eq!(slot["index"], index);
            }
        }
        assert_eq!(schema["boss"][242]["missing"]["value"], -1.0);
        assert_eq!(schema["director"][149]["missing"]["kind"], "map_origin");
        assert_eq!(schema["boss"][132]["saturation"]["upper"], 1.5);
        assert_eq!(schema["boss"][132]["saturation"]["kind"], "clamp");
        assert_eq!(schema["boss"][118]["saturation"]["kind"], "semantic");
        assert!(schema["director"][6]["saturation"]["upper"].is_null());
    }

    #[test]
    fn schema_stays_finite_in_dense_crowd_and_full_coop() {
        let mut world = World::new();
        world.bosses.boss_pos[0] = Vec2::new(1000.0, 1000.0);
        for id in 2..=8u8 {
            world.add_coop_boss(id, world.bosses.boss_pos[0] + Vec2::new(f32::from(id) * 50.0, 0.0), "ally", 0);
        }
        for id in 1..=128 {
            world.mobs.push(MobEntity::new_test(id, world.bosses.boss_pos[0], 1));
        }
        for tier in [17, 18] {
            world.mobs.push(MobEntity::new_test(900 + usize::from(tier), world.bosses.boss_pos[0], tier));
        }
        world.rebuild_spatial_grid();
        let boss = extract_boss_observations(&world, 0);
        let director = extract_director_observations(&world, 0.0);
        check_features(BOSS_SENSOR_FEATURES, &boss);
        check_features(DIRECTOR_SENSOR_FEATURES, &director);
        assert_eq!(boss[12], 1.0, "same-cell threat saturates");
        assert_eq!(boss[132], 1.5, "nearby mob count saturates");
        assert_eq!(director[46], 128.0 / 328.0, "army count excludes hero tiers");
        assert_eq!(director[139], 1.0, "full team size");
        assert_eq!(director[176], 1.0, "eighth team slot populated");

        world.bosses.boss_health[0].current = 0.0;
        let director = extract_director_observations(&world, 0.0);
        check_features(DIRECTOR_SENSOR_FEATURES, &director);
        assert_eq!(director[0], world.bosses.boss_pos[1].x / MAP_WIDTH);
        assert_eq!(director[140], 7.0 / 8.0);
        assert_eq!(director[148], 0.0, "primary slot is downed");
        assert_eq!(director[152], 1.0, "first coop slot remains alive");

        world.mobs.retain(|mob| matches!(mob.tier, 17 | 18));
        world.rebuild_spatial_grid();
        let director = extract_director_observations(&world, 0.0);
        assert_eq!(director[46], 0.0, "heroes are excluded from regular army counts");
        assert_eq!(director[128], 0.02, "heroes are still proximity pressure");
    }

    #[test]
    fn coop_boss_observes_its_own_state_and_preserves_ally_slots() {
        let mut world = World::new();
        let actor_pos = Vec2::new(2000.0, 2000.0);
        world.bosses.boss_pos[0] = actor_pos - Vec2::new(130.0, 0.0);
        for (id, dx) in [(2, 120.0), (3, -90.0), (4, 0.0), (5, 160.0), (6, 20.0), (7, -30.0), (8, 80.0)] {
            assert!(world.add_coop_boss(id, actor_pos + Vec2::new(dx, 0.0), "ally", 0));
        }
        let actor = world.bosses.index_of(4).unwrap();
        world.bosses.boss_health[actor].current = 300.0;
        world.bosses.boss_facing[actor] = Vec2::Y;

        let obs = extract_boss_observations(&world, actor);
        assert_eq!(obs[116], 0.25);
        assert_eq!([obs[257], obs[258]], [0.0, 1.0]);
        // The primary occupies the actor's former ally slot. Players 6–8 are
        // excluded from the four-slot subset even at a shorter distance.
        let expected = [-90.0, 120.0, -130.0, 160.0].map(|dx| dx / MAP_WIDTH);
        assert_eq!([obs[239], obs[243], obs[247], obs[251]], expected);
        assert_eq!(world.bosses.id[0], 1);
    }

    #[test]
    fn boss_structure_summary_uses_entities_outside_the_nearest_four() {
        let mut world = World::new();
        world.bosses.boss_pos[0] = Vec2::new(1000.0, 1000.0);
        world.structures.clear();
        for dx in [101.0, 100.0, 30.0, 20.0, 10.0] {
            let pos = world.bosses.boss_pos[0] + Vec2::new(dx, 0.0);
            crate::content::structures::spawn_blood_altar(&mut world, pos);
            *world.structures.last_mut().unwrap().pos = pos;
        }
        let obs = extract_boss_observations(&world, 0);
        assert_eq!(obs[169], 1100.0 / MAP_WIDTH, "fourth nearest altar");
        assert_eq!(obs[237], 1.0 / MAP_DIAGONAL, "nearest neighbor is fifth altar");
        assert_eq!(obs[255], 5.0 / 12.0, "all living altars");
        assert_eq!(obs[259], (524.0 / 10.0) / MAP_DIAGONAL, "all ten altar pairs");

        world.structures.clear();
        let obs = extract_boss_observations(&world, 0);
        assert_eq!(obs[150], 0.0, "scratch does not retain removed altars");
        assert_eq!(obs[259], 1.0, "missing mean altar distance");
    }

    #[test]
    fn test_boss_altar_and_obelisk_sensors_and_inter_distances() {
        let mut world = World::new();
        world.bosses.boss_pos[0] = Vec2::new(1000.0, 1000.0);
        world.structures.clear();

        // Ставим Алтарь Крови на (1300, 1400)
        let altar_pos = Vec2::new(1300.0, 1400.0);
        world.structures.push(StructureEntity {
            id: 101,
            pos: altar_pos,
            health: Health::new(500.0),
            resistances: Default::default(),
            faction: Faction::Director,
            radius: 40.0,
            structure_type: crate::content::structures::STRUCTURE_ALTAR,
            pulse_timer: 0.0,
            spawn_timer: 0.0,
            lifetime: 0.0,
            max_lifetime: 0.0,
            is_active: true,
            state_timer: 0.0,
        });

        // Ставим Обелиск на (1600, 1800)
        let obelisk_pos = Vec2::new(1600.0, 1800.0);
        world.structures.push(StructureEntity {
            id: 102,
            pos: obelisk_pos,
            health: Health::new(2000.0),
            resistances: Default::default(),
            faction: Faction::Director,
            radius: 75.0,
            structure_type: crate::content::structures::STRUCTURE_OBELISK,
            pulse_timer: 0.0,
            spawn_timer: 0.0,
            lifetime: 0.0,
            max_lifetime: 0.0,
            is_active: true,
            state_timer: 15.0, // Активный разлом, 15с до прорыва
        });

        let obs = extract_boss_observations(&world, 0);

        // 1. Ближайший алтарь [150..156]:
        assert_eq!(obs[150], 1.0, "Алтарь должен быть обнаружен");
        let expected_altar_x = (altar_pos.x / MAP_WIDTH).clamp(0.0, 1.0);
        let expected_altar_y = (altar_pos.y / MAP_HEIGHT).clamp(0.0, 1.0);
        assert!((obs[151] - expected_altar_x).abs() < 1e-5, "Точный X алтаря");
        assert!((obs[152] - expected_altar_y).abs() < 1e-5, "Точный Y алтаря");

        let boss_to_altar_dist = altar_pos.distance(world.bosses.boss_pos[0]); // sqrt(300^2 + 400^2) = 500
        let expected_dist_norm = (boss_to_altar_dist / MAP_DIAGONAL).clamp(0.0, 1.0);
        assert!((obs[153] - expected_dist_norm).abs() < 1e-4, "Расстояние от босса до алтаря");

        // 2. Обелиск [174..179]:
        assert_eq!(obs[174], 1.0, "Обелиск должен присутствовать");
        assert!((obs[175] - obelisk_pos.x / MAP_WIDTH).abs() < 1e-5, "Точный X обелиска");
        assert!((obs[176] - obelisk_pos.y / MAP_HEIGHT).abs() < 1e-5, "Точный Y обелиска");
        let expected_obelisk_dist = obelisk_pos.distance(world.bosses.boss_pos[0]); // sqrt(600^2 + 800^2) = 1000
        assert!((obs[177] - expected_obelisk_dist / MAP_DIAGONAL).abs() < 1e-4, "Расстояние босс-обелиск");

        // 3. Активный разлом [194..199]:
        assert_eq!(obs[194], 1.0, "Активный разлом должен быть обнаружен");
        assert!((obs[195] - 15.0 / 20.0).abs() < 1e-5, "Таймер прорыва разлома");
        assert!((obs[198] - expected_obelisk_dist / MAP_DIAGONAL).abs() < 1e-4, "Расстояние босс-разлом");

        // 4. Топологическая сеть расстояний:
        // Двудольная матрица: Алтарь 0 ↔ Обелиск 0 [индекс 205]:
        let altar_to_obelisk_dist = obelisk_pos.distance(altar_pos); // sqrt(300^2 + 400^2) = 500
        assert!((obs[205] - altar_to_obelisk_dist / MAP_DIAGONAL).abs() < 1e-4, "Расстояние алтарь-обелиск в матрице");

        // Маршрутный коридор к Активному Разлому: Altar 0 ↔ Rift [индекс 227]:
        assert!((obs[227] - altar_to_obelisk_dist / MAP_DIAGONAL).abs() < 1e-4, "Расстояние алтарь-разлом в коридоре");
    }

    #[test]
    fn test_altar_adjacent_placement_and_wall_barricade() {
        let mut world = World::new();
        world.structures.clear();

        // 1. Ставим Алтарь в точку (550, 550) - сетка 100x100
        let altar1 = crate::content::structures::snap_altar_to_grid(Vec2::new(550.0, 550.0));
        assert!(crate::content::structures::can_place_blood_altar(&world, altar1));
        crate::content::structures::spawn_blood_altar(&mut world, altar1);

        // 2. Ставим второй Алтарь в СОСЕДНЮЮ клетку 100x100 (650, 550) - соприкасаются гранями, расстояние ровно 100px!
        let altar2 = crate::content::structures::snap_altar_to_grid(Vec2::new(650.0, 550.0));
        assert!(crate::content::structures::can_place_blood_altar(&world, altar2), "Алтарь 100x100 должен ставиться вплотную к другому алтарю");

        // 3. Попытка наложить алтарь со сдвигом 50px (перекрытие) должна блокироваться:
        let overlapping_altar = crate::content::structures::snap_altar_to_grid(Vec2::new(550.0, 550.0));
        assert!(!crate::content::structures::can_place_blood_altar(&world, overlapping_altar), "Нельзя накладывать алтари друг на друга");

        // 4. Ставим Стену в соседнюю клетку 50x50 (475, 525) - расстояние до центра алтаря ровно 75px (50 + 25):
        // Баррикада алтаря вплотную!
        let wall = crate::content::structures::snap_to_build_grid(Vec2::new(475.0, 525.0));
        assert!(crate::content::structures::can_place_wall(&world, wall), "Стена 50x50 должна ставиться вплотную к алтарю 100x100");

        // 5. Но стена поверх алтаря (525, 525) - расстояние 25px < 70px - должна блокироваться:
        let overlapping_wall = crate::content::structures::snap_to_build_grid(Vec2::new(525.0, 525.0));
        assert!(!crate::content::structures::can_place_wall(&world, overlapping_wall), "Нельзя ставить стену поверх алтаря");
    }

    #[test]
    fn test_altar_economy_and_spawn_scaling() {
        // Скелеты (тир 1, count 8): интервал призыва ровно 1.0с
        let spawn_t1 = crate::content::structures::altar_spawn_interval(1);
        assert!((spawn_t1 - 1.0).abs() < 1e-5, "Скелеты спавнятся раз в 1.0с при count=8");

        // Жнец (тир 8, count 1): интервал 8.0с
        let spawn_t8 = crate::content::structures::altar_spawn_interval(8);
        assert!((spawn_t8 - 8.0).abs() < 1e-5, "Жнец смерти спавнится раз в 8.0с при count=1");

        // Стоимость алтаря растет с ценой моба:
        let cost_t1 = crate::content::structures::altar_cost(1);
        let cost_t2 = crate::content::structures::altar_cost(2);
        let cost_t8 = crate::content::structures::altar_cost(8);
        assert!(cost_t2 > cost_t1);
        assert!(cost_t8 > cost_t2);

        // Кулдаун алтарей: Т1 = 14с, Т2 = 21с (+7с), Т8 = 14 + 7*7 = 63с
        let cd_t1 = crate::content::structures::altar_cooldown(1);
        let cd_t2 = crate::content::structures::altar_cooldown(2);
        let cd_t8 = crate::content::structures::altar_cooldown(8);
        assert_eq!(cd_t1, 14.0, "Тир 1 (скелеты) имеет КД ровно 14.0 секунд");
        assert_eq!(cd_t2, 21.0, "Тир 2 (гончие) имеет КД ровно 21.0 секунду (+7с)");
        assert_eq!(cd_t8, 63.0, "Тир 8 (жнец) имеет КД ровно 63.0 секунды (14 + 7*7)");
    }

    #[test]
    fn short_match_uses_its_own_phase() {
        let mut world = World::new();
        world.match_rules = crate::core::time::MatchRules::with_cap_seconds(30.0);
        world.simulation_tick = 300;
        world.game_time = 15.0;
        assert_eq!(extract_boss_observations(&world, 0)[142], 0.5);
        assert_eq!(extract_director_observations(&world, world.game_time)[47], 0.5);
    }

    #[test]
    fn column_grid_matches_row_oracle_in_grid_order_after_compaction() {
        use crate::ecs::world::MobEntity;
        let mut world = World::seeded(166, true);
        let center = Vec2::new(1600.0, 1200.0);
        world.mobs.clear();
        for (i, (dx, dy)) in [(0.0, 0.0), (250.0, 0.0), (100.0, 0.0), (-20.0, 0.0), (-249.0, 0.0), (600.0, 0.0)].into_iter().enumerate() {
            let mut mob = MobEntity::new_test(i + 1, center + Vec2::new(dx, dy), 1 + i as u8);
            if i == 2 { mob.health.current = 0.0; }
            if i == 3 { mob.is_elite = true; }
            world.mobs.push(mob);
        }
        world.mobs.retain(|mob| mob.id != 1);
        world.rebuild_spatial_grid();
        let mut candidates = Vec::new();
        world.spatial_grid.query_nearby_into(center, BOSS_HALF + 8.0, &mut candidates);
        let expected: Vec<_> = candidates.into_iter().filter_map(|slot| {
            let row = world.mobs.visible().get(slot)?;
            if !row.health.is_alive() { return None; }
            let (r, c) = boss_cell_of(row.pos.x - center.x, row.pos.y - center.y)?;
            Some((r, c, slot, row.tier, row.is_elite))
        }).collect();
        let visible = world.mobs.visible();
        let mut selected = Vec::new();
        visit_boss_mob_cells(&world, center, |r, c, slot| {
            selected.push((r, c, slot, visible.tiers()[slot], visible.elite_flags()[slot]));
        });
        assert_eq!(selected, expected);
        assert_eq!(selected.len(), 2);
    }

    #[test]
    fn packed_approach_keeps_grid_filters_and_first_equal_time_threat() {
        use crate::ecs::components::combat::DamageType;
        use crate::ecs::world::{AcidPoolEntity, ProjectileEntity, SoulGemEntity};

        let mut world = World::seeded(23, true);
        let center = Vec2::new(2400.0, 1800.0);
        world.bosses.boss_pos[0] = center;
        world.bosses.boss_vel[0] = Vec2::ZERO;
        world.projectiles.clear();
        world.acid_pools.clear();
        world.gems.clear();

        let mut add_shot = |id, offset, faction, lifetime, pierce, damage| {
            let pos = center + offset;
            world.projectiles.push(ProjectileEntity {
                id, pos, prev_pos: pos, vel: Vec2::new(-200.0, 0.0), radius: 5.0,
                damage, damage_type: DamageType::Physical, armor_penetration: 0.0,
                pierce, lifetime, faction, owner_boss_id: None, homing_strength: 0.0,
                source_weapon: None,
            });
        };
        // Both live threats reach closest approach at 0.5 s and are in the same grid cell.
        // The first must retain its positive lateral value, not the second's negative value.
        add_shot(1, Vec2::new(100.0, -12.0), Faction::Director, 2.0, 1, 25.0);
        add_shot(2, Vec2::new(100.0, 12.0), Faction::Director, 2.0, 1, 50.0);
        add_shot(3, Vec2::ZERO, Faction::Director, 0.0, 1, 100.0);
        add_shot(4, Vec2::ZERO, Faction::Director, 2.0, 0, 100.0);
        for id in 5..320 {
            add_shot(id, Vec2::ZERO, Faction::Boss, 2.0, 1, 100.0);
        }
        for (is_director_source, lifetime, dps) in [(true, 1.0, 10.0), (false, 1.0, 20.0), (true, 0.0, 20.0)] {
            world.acid_pools.push(AcidPoolEntity {
                id: 0, pos: center, radius: 10.0, lifetime, dps, corrosive: true,
                is_director_source, owner_boss_id: None,
            });
        }
        for (id, offset) in [(1, Vec2::new(-30.0, 0.0)), (2, Vec2::new(30.0, 0.0))] {
            world.gems.push(SoulGemEntity { id, pos: center + offset, xp_value: 1.0, is_magnet: true });
        }
        let obs = extract_boss_observations(&world, 0);
        let mut grid = [0.0f32; BOSS_GRID * BOSS_GRID];
        for (offset, weight) in [(Vec2::new(100.0, -12.0), 0.25), (Vec2::new(100.0, 12.0), 0.5)] {
            let (r, c) = boss_cell_of(offset.x, offset.y).unwrap();
            grid[r * BOSS_GRID + c] += weight;
        }
        assert_eq!(&obs[25..50], &grid);
        assert_eq!(obs[50 + 12], 0.5);
        assert_eq!(obs[50..75].iter().filter(|&&x| x > 0.0).count(), 1);
        assert_eq!(obs[130].to_bits(), (1.0f32 / 1.5).to_bits());
        assert!(obs[131] > 0.0);
        assert_eq!(obs[136].to_bits(), (-30.0f32 / MAP_WIDTH).to_bits());
        assert_eq!(obs[139].to_bits(), (-30.0f32 / 450.0).to_bits());
        assert_eq!(obs[149].to_bits(), (12.0f32 / 160.0).to_bits());
    }

    #[test]
    fn director_mob_columns_keep_army_and_broad_query_distinct() {
        use crate::ecs::world::MobEntity;
        let mut world = World::seeded(171, true);
        let origin = Vec2::new(1600.0, 1600.0);
        world.bosses.boss_pos[0] = origin;
        world.mobs.clear();
        for (i, (offset, tier, alive)) in [
            (Vec2::new(10.0, 0.0), 1, true),
            (Vec2::new(200.0, 200.0), 16, true),
            (Vec2::new(-10.0, 0.0), 17, true),
            (Vec2::new(20.0, 0.0), 3, false),
            (Vec2::new(1200.0, 1200.0), 2, true),
        ].into_iter().enumerate() {
            let mut mob = MobEntity::new_test(i + 1, origin + offset, tier);
            if !alive { mob.health.current = 0.0; }
            world.mobs.push(mob);
        }
        world.rebuild_spatial_grid();

        let mut nearby = Vec::new();
        world.spatial_grid.query_nearby_into(origin, 250.0, &mut nearby);
        let legacy_count = nearby.iter().filter(|&&slot| {
            world.mobs.visible().get(slot).is_some_and(|row| row.health.is_alive())
        }).count();
        assert_eq!(legacy_count, 3); // Includes living tier 17 and diagonal broad-phase neighbour.
        let army: Vec<_> = world.mobs.visible().iter().filter(|row| row.health.is_alive() && (1..=16).contains(&row.tier)).collect();
        let denom = 1.0 / army.len() as f32;
        let centroid = army.iter().fold(Vec2::ZERO, |sum, row| sum + row.pos) * denom;
        let circle_count = army.iter().filter(|row| row.pos.distance(origin) <= 250.0).count();
        let obs = extract_director_observations(&world, 0.0);
        for (i, expected) in [
            (80, army.len() as f32 / 500.0),
            (81, (centroid.x - origin.x) / 800.0),
            (82, (centroid.y - origin.y) / 800.0),
            (85, circle_count as f32 * denom),
            (128, legacy_count as f32 / 100.0),
        ] {
            assert_eq!(obs[i].to_bits(), expected.to_bits(), "sensor {i}");
        }
    }

    #[test]
    fn test_sensor_schema_437_contract_and_digest() {
        use crate::ecs::components::combat::DamageType;
        use crate::ecs::components::inventory::{PassiveSlot, WeaponSlot};
        use crate::ecs::world::{AcidPoolEntity, MobEntity, ProjectileEntity};

        assert_eq!(BOSS_OBS_SIZE, 260);
        assert_eq!(DIRECTOR_INPUT_SIZE, 177);
        assert_eq!(TOTAL_SENSOR_SCHEMA_DIM, 437);

        let build_fixture = || {
            let mut world = World::new();
            world.is_headless = true;
            world.bosses.boss_pos[0] = Vec2::new(2400.0, 1800.0);
            world.bosses.boss_vel[0] = Vec2::new(90.0, -40.0);
            world.bosses.boss_facing[0] = Vec2::new(1.0, -0.5).normalize();
            world.game_time = 123.5;
            world.match_rules = crate::core::time::MatchRules::with_cap_seconds(300.0);
            world.bosses.boss_inventory[0].weapons.push(WeaponSlot {
                kind: WeaponType::ArcaneScepter,
                level: 4,
                cooldown_timer: 0.2,
                base_cooldown: 0.7,
                damage: 32.0,
                is_evolved: false,
                limit_break_level: 0,
                bonus_projectiles: 0,
            });
            world.bosses.boss_inventory[0].passives.push(PassiveSlot {
                kind: PassiveType::OccultPrism,
                level: 2,
            });
            world.add_coop_boss(2, Vec2::new(2650.0, 1950.0), "Wingman".to_string(), 1);

            world.structures.clear();
            world.structures.push(StructureEntity {
                id: 201,
                pos: Vec2::new(2700.0, 1750.0),
                health: Health::new(600.0),
                resistances: Default::default(),
                faction: Faction::Director,
                radius: 40.0,
                structure_type: crate::content::structures::STRUCTURE_ALTAR,
                pulse_timer: 0.5,
                spawn_timer: 1.0,
                lifetime: 0.0,
                max_lifetime: 0.0,
                is_active: true,
                state_timer: 0.0,
            });
            world.structures.push(StructureEntity {
                id: 202,
                pos: Vec2::new(3100.0, 2200.0),
                health: Health::new(2000.0),
                resistances: Default::default(),
                faction: Faction::Director,
                radius: 75.0,
                structure_type: crate::content::structures::STRUCTURE_OBELISK,
                pulse_timer: 0.0,
                spawn_timer: 0.0,
                lifetime: 0.0,
                max_lifetime: 0.0,
                is_active: true,
                state_timer: 12.0,
            });

            let m1 = MobEntity::new_test(301, Vec2::new(2460.0, 1820.0), 3);
            let mut m2 = MobEntity::new_test(302, Vec2::new(2520.0, 1900.0), 8);
            m2.is_elite = true;
            world.mobs.push(m1);
            world.mobs.push(m2);
            world.rebuild_spatial_grid();

            world.projectiles.push(ProjectileEntity {
                id: 401,
                pos: Vec2::new(2550.0, 1800.0),
                prev_pos: Vec2::new(2550.0, 1800.0),
                vel: Vec2::new(-280.0, 0.0),
                radius: 8.0,
                damage: 24.0,
                damage_type: DamageType::Fire,
                armor_penetration: 0.0,
                pierce: 1,
                lifetime: 1.5,
                faction: Faction::Director,
                owner_boss_id: None,
                homing_strength: 0.0,
                source_weapon: None,
            });

            world.acid_pools.push(AcidPoolEntity { id: 0,
                pos: Vec2::new(2440.0, 1790.0),
                radius: 45.0,
                lifetime: 3.0,
                dps: 15.0,
                corrosive: true,
                is_director_source: true,
                owner_boss_id: None,
            });

            world
        };

        let world_a = build_fixture();
        let world_b = build_fixture();

        let boss_obs_a = extract_boss_observations(&world_a, 0);
        let dir_obs_a = extract_director_observations(&world_a, 123.5);
        let boss_obs_b = extract_boss_observations(&world_b, 0);
        let dir_obs_b = extract_director_observations(&world_b, 123.5);

        assert_eq!(boss_obs_a.len() + dir_obs_a.len(), TOTAL_SENSOR_SCHEMA_DIM);
        for (idx, &v) in boss_obs_a.iter().chain(dir_obs_a.iter()).enumerate() {
            assert!(v.is_finite(), "Sensor {} must be finite, got {}", idx, v);
        }

        let digest_a = compute_sensor_schema_437_digest(&boss_obs_a, &dir_obs_a);
        let digest_b = compute_sensor_schema_437_digest(&boss_obs_b, &dir_obs_b);
        assert_eq!(digest_a, digest_b, "437-sensor digest must be deterministic");
        // Includes the independent observation semantics version in addition to the 437 values.
        const EXPECTED_SENSOR_437_DIGEST: u64 = 0x316b3a1e8510d9d1;
        assert_eq!(
            digest_a,
            EXPECTED_SENSOR_437_DIGEST,
            "437-sensor schema digest drifted: got {:#018x}, expected {:#018x}",
            digest_a,
            EXPECTED_SENSOR_437_DIGEST
        );
    }
}
