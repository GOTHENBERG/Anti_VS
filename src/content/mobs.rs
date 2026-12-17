use glam::Vec2;
#[cfg(feature = "allocation-profile")]
use crate::audit_timing::{Section, scope};
use crate::core::rand;
use crate::ecs::components::combat::{Health, Resistances, StatusEffects};
use crate::ecs::world::{MAX_BOSSES, MobEntity, PRIMARY_BOSS_ID, World};

pub struct SquadConfig {
    pub tier: u8,
    pub name: &'static str,
    pub cost: f32,
    pub count: usize,
    pub cooldown: f32,
    pub unlock_spent_threshold: f32,
    pub description: &'static str,
}

/// World-space distance, shared by the approach and actual cast checks.
/// The spell is ready only *inside* the radius; cooldown does not affect walking.
#[inline]
pub fn cast_range(tier: u8) -> Option<f32> {
    match tier {
        3 => Some(310.), 7 => Some(360.), 8 => Some(420.),
        11 => Some(380.), 15 => Some(440.), 16 => Some(500.),
        _ => None,
    }
}

#[inline]
pub fn is_ranged_tier(tier: u8) -> bool {
    cast_range(tier).is_some()
}

pub(crate) const BOSS_BODY_RADIUS: f32 = 24.0;
pub(crate) const ECHO_SPEED: f32 = 190.;
pub(crate) const ECHO_LIFETIME: f32 = 3.;

/// Extra reach affects only ordinary melee. It does not enlarge collision,
/// projectiles, collection, orbitals, or a kamikaze's fuse/blast.
#[inline]
pub(crate) fn contact_reach(tier: u8, radius: f32) -> f32 {
    let physical = BOSS_BODY_RADIUS + radius;
    // A ten-unit disk gap is not enough for a tall helmet or wide sprites.
    // Lower bounds use the envelope of both idle/walk mirrors, 16 bearings,
    // and the extremes of the swing. These are gameplay constants, independent
    // of the client-selected pack, camera zoom, or loaded image dimensions.
    let floor = match tier {
        1 => 55., 2 => 62., 4 => 64., 6 => 60., 9 => 58.,
        10 => 62., 12 => 71., 14 => 57.,
        17 if radius >= 50. => 117., // The small ranged echo isn't a full hero.
        18 => 133.,
        _ => return physical,
    };
    (physical + 11.).max(floor)
}

impl SquadConfig {
    #[inline]
    pub fn is_ranged(&self) -> bool {
        is_ranged_tier(self.tier)
    }
}

pub fn get_squad_config(tier: u8) -> SquadConfig {
    match tier {
        1 => SquadConfig {
            tier: 1,
            name: "Скелеты-пехотинцы",
            cost: 15.0,
            count: 8,
            cooldown: 1.5,
            unlock_spent_threshold: 0.0, // Доступны сразу
            description: "Быстрый спавн пушечного мяса. Замедляют босса при ударе.",
        },
        2 => SquadConfig {
            tier: 2,
            name: "Чёрные гончие",
            cost: 35.0,
            count: 5,
            cooldown: 2.5,
            unlock_spent_threshold: 150.0,
            description: "Скорость 160. Бегут на опережение и отрезают пути отхода.",
        },
        3 => SquadConfig {
            tier: 3,
            name: "Культисты-стрелки",
            cost: 70.0,
            count: 5,
            cooldown: 4.0,
            unlock_spent_threshold: 400.0,
            description: "Дальний бой. Расстреливают босса вне радиуса контактных аур.",
        },
        4 => SquadConfig {
            tier: 4,
            name: "Ледяные големы",
            cost: 150.0,
            count: 2,
            cooldown: 6.0,
            unlock_spent_threshold: 1000.0,
            description: "Тяжелая броня. Не отбрасываются. Иммунитет ко льду, уязвимы к огню.",
        },
        5 => SquadConfig {
            tier: 5,
            name: "Камикадзе",
            cost: 300.0,
            count: 3,
            cooldown: 8.0,
            unlock_spent_threshold: 2500.0,
            description: "Взрываются при контакте, нанося колоссальный урон по площади.",
        },
        6 => SquadConfig {
            tier: 6,
            name: "Демоны теней",
            cost: 500.0,
            count: 2,
            cooldown: 10.0,
            unlock_spent_threshold: 4000.0,
            description: "Скрытные ассасины. Телепортируются за спину босса, сбивая прицел.",
        },
        7 => SquadConfig {
            tier: 7,
            name: "Огненные элементали",
            cost: 850.0,
            count: 2,
            cooldown: 12.0,
            unlock_spent_threshold: 6500.0,
            description: "100% иммунитет к огню. Плюются огненными шарами и жгут землю.",
        },
        8 => SquadConfig {
            tier: 8,
            name: "Жнец Смерти (Титан)",
            cost: 1800.0,
            count: 1,
            cooldown: 20.0,
            unlock_spent_threshold: 10000.0,
            description: "Мини-босс орды! 3920 HP, гигантская коса смерти, не отбрасывается.",
        },
        9 => SquadConfig {
            tier: 9,
            name: "Дред-Фаланга",
            cost: 250.0,
            count: 8,
            cooldown: 2.5,
            unlock_spent_threshold: 15000.0,
            description: "Элитная нежить в обсидиановых латах. Несгибаемый строй с тяжелыми щитами.",
        },
        10 => SquadConfig {
            tier: 10,
            name: "Адские Гончие",
            cost: 600.0,
            count: 5,
            cooldown: 3.5,
            unlock_spent_threshold: 22000.0,
            description: "Скорость 180! Церберы с огненным дыханием, стремительно окружающие цель.",
        },
        11 => SquadConfig {
            tier: 11,
            name: "Архикультисты Бездны",
            cost: 1100.0,
            count: 5,
            cooldown: 5.5,
            unlock_spent_threshold: 30000.0,
            description: "Снайперы Бездны. Запускают самонаводящиеся темные сгустки издалека.",
        },
        12 => SquadConfig {
            tier: 12,
            name: "Обсидиановые Колоссы",
            cost: 2200.0,
            count: 2,
            cooldown: 8.0,
            unlock_spent_threshold: 40000.0,
            description: "2030 HP, 30 брони. Живые крепости, блокирующие все снаряды босса.",
        },
        13 => SquadConfig {
            tier: 13,
            name: "Проклятые Мучители",
            cost: 3500.0,
            count: 3,
            cooldown: 10.0,
            unlock_spent_threshold: 52000.0,
            description: "Сверхбыстрые взрывники (550 чистый урон). Детонируют при сближении.",
        },
        14 => SquadConfig {
            tier: 14,
            name: "Призрачные Ловчие",
            cost: 5500.0,
            count: 2,
            cooldown: 12.0,
            unlock_spent_threshold: 68000.0,
            description: "Высшие демоны тьмы (2520 HP). Фазовый сдвиг сквозь преграды прямо к боссу.",
        },
        15 => SquadConfig {
            tier: 15,
            name: "Солнечные Архонты",
            cost: 8500.0,
            count: 2,
            cooldown: 15.0,
            unlock_spent_threshold: 85000.0,
            description: "Падшие серафимы (3640 HP, 100% огонь). Испепеляют поле боя солнечным гневом.",
        },
        16 => SquadConfig {
            tier: 16,
            name: "Аватар Забвения (Колосс)",
            cost: 18000.0,
            count: 1,
            cooldown: 25.0,
            unlock_spent_threshold: 110000.0,
            description: "Верховный владыка Бездны! 11900 HP, 45 брони, сокрушительные рассекающие удары.",
        },
        17 => SquadConfig {
            tier: 17,
            name: "Владыка Пустоты (Герой)",
            cost: 4500.0,
            count: 1,
            cooldown: 60.0,
            unlock_spent_threshold: 0.0,
            description: "Герой Пустоты: Чёрные Дыры со станом, мини-копии, грави-щит. Вдвое медленнее, через 60с входит в Ярость.",
        },
        18 => SquadConfig {
            tier: 18,
            name: "Архидемон Инферно (Герой)",
            cost: 6000.0,
            count: 1,
            cooldown: 60.0,
            unlock_spent_threshold: 0.0,
            description: "Герой Инферно: Лавовые разломы, костяной загон, шипастый панцирь и Судный Метеор. Медленный титан Ярости.",
        },
        _ => SquadConfig {
            tier: 16,
            name: "Аватар Забвения (Колосс)",
            cost: 18000.0,
            count: 1,
            cooldown: 25.0,
            unlock_spent_threshold: 110000.0,
            description: "Верховный владыка Бездны! 11900 HP, 45 брони, сокрушительные рассекающие удары.",
        },
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MobBaseStats {
    pub base_hp: f32,
    pub base_spd: f32,
    pub base_dmg: f32,
    pub base_rad: f32,
    pub flat_armor: f32,
    pub phys_res: f32,
    pub ice_res: f32,
    pub fire_res: f32,
    pub is_undead: bool,
    pub knockback_immune: bool,
}

/// Базовые характеристики мобов и героев.
/// HP всех мобов (тиры 1-16) увеличено на 40%, героев (тиры 17-18) — на 100%.
pub fn get_mob_base_stats(tier: u8) -> MobBaseStats {
    match tier {
        1 => MobBaseStats { base_hp: 44.8, base_spd: 105.0, base_dmg: 7.0, base_rad: 10.0, flat_armor: 0.0, phys_res: 0.05, ice_res: 0.0, fire_res: 0.0, is_undead: true, knockback_immune: false },
        2 => MobBaseStats { base_hp: 70.0, base_spd: 160.0, base_dmg: 12.0, base_rad: 11.0, flat_armor: 1.0, phys_res: 0.10, ice_res: 0.0, fire_res: 0.0, is_undead: false, knockback_immune: false },
        3 => MobBaseStats { base_hp: 105.0, base_spd: 80.0, base_dmg: 16.0, base_rad: 13.0, flat_armor: 2.0, phys_res: 0.15, ice_res: 0.0, fire_res: 0.0, is_undead: true, knockback_immune: false },
        4 => MobBaseStats { base_hp: 532.0, base_spd: 52.0, base_dmg: 32.0, base_rad: 22.0, flat_armor: 14.0, phys_res: 0.35, ice_res: 1.0, fire_res: -0.50, is_undead: false, knockback_immune: true },
        5 => MobBaseStats { base_hp: 182.0, base_spd: 185.0, base_dmg: 0.0, base_rad: 15.0, flat_armor: 2.0, phys_res: 0.10, ice_res: 0.0, fire_res: 0.0, is_undead: true, knockback_immune: false },
        6 => MobBaseStats { base_hp: 770.0, base_spd: 140.0, base_dmg: 42.0, base_rad: 18.0, flat_armor: 8.0, phys_res: 0.25, ice_res: 0.20, fire_res: 0.20, is_undead: false, knockback_immune: false },
        7 => MobBaseStats { base_hp: 1190.0, base_spd: 95.0, base_dmg: 55.0, base_rad: 20.0, flat_armor: 10.0, phys_res: 0.20, ice_res: -0.40, fire_res: 1.00, is_undead: false, knockback_immune: false },
        8 => MobBaseStats { base_hp: 3920.0, base_spd: 68.0, base_dmg: 95.0, base_rad: 28.0, flat_armor: 24.0, phys_res: 0.45, ice_res: 0.30, fire_res: 0.30, is_undead: true, knockback_immune: true },
        9 => MobBaseStats { base_hp: 168.0, base_spd: 115.0, base_dmg: 24.0, base_rad: 12.0, flat_armor: 6.0, phys_res: 0.25, ice_res: 0.10, fire_res: 0.10, is_undead: true, knockback_immune: true },
        10 => MobBaseStats { base_hp: 266.0, base_spd: 180.0, base_dmg: 38.0, base_rad: 14.0, flat_armor: 4.0, phys_res: 0.20, ice_res: 0.0, fire_res: 0.50, is_undead: false, knockback_immune: false },
        11 => MobBaseStats { base_hp: 448.0, base_spd: 90.0, base_dmg: 48.0, base_rad: 15.0, flat_armor: 6.0, phys_res: 0.25, ice_res: 0.10, fire_res: 0.10, is_undead: true, knockback_immune: false },
        12 => MobBaseStats { base_hp: 2030.0, base_spd: 58.0, base_dmg: 85.0, base_rad: 26.0, flat_armor: 30.0, phys_res: 0.55, ice_res: 0.80, fire_res: -0.30, is_undead: false, knockback_immune: true },
        13 => MobBaseStats { base_hp: 910.0, base_spd: 205.0, base_dmg: 0.0, base_rad: 18.0, flat_armor: 8.0, phys_res: 0.20, ice_res: 0.10, fire_res: 0.10, is_undead: true, knockback_immune: false },
        14 => MobBaseStats { base_hp: 2520.0, base_spd: 155.0, base_dmg: 110.0, base_rad: 22.0, flat_armor: 16.0, phys_res: 0.40, ice_res: 0.30, fire_res: 0.30, is_undead: false, knockback_immune: false },
        15 => MobBaseStats { base_hp: 3640.0, base_spd: 110.0, base_dmg: 140.0, base_rad: 24.0, flat_armor: 22.0, phys_res: 0.35, ice_res: -0.20, fire_res: 1.00, is_undead: false, knockback_immune: false },
        16 => MobBaseStats { base_hp: 11900.0, base_spd: 75.0, base_dmg: 280.0, base_rad: 34.0, flat_armor: 45.0, phys_res: 0.65, ice_res: 0.50, fire_res: 0.50, is_undead: true, knockback_immune: true },
        17 => MobBaseStats { base_hp: 32000.0, base_spd: 48.0, base_dmg: 180.0, base_rad: 68.0, flat_armor: 35.0, phys_res: 0.50, ice_res: 0.40, fire_res: 0.40, is_undead: true, knockback_immune: true },
        18 => MobBaseStats { base_hp: 44000.0, base_spd: 45.0, base_dmg: 240.0, base_rad: 78.0, flat_armor: 48.0, phys_res: 0.60, ice_res: 0.20, fire_res: 1.00, is_undead: false, knockback_immune: true },
        _ => MobBaseStats { base_hp: 32000.0, base_spd: 48.0, base_dmg: 180.0, base_rad: 68.0, flat_armor: 35.0, phys_res: 0.50, ice_res: 0.40, fire_res: 0.40, is_undead: true, knockback_immune: true },
    }
}

/// Спавн отряда мобов кольцом вокруг босса на границе видимости
pub fn spawn_squad_perimeter(world: &mut World, tier: u8) {
    spawn_squad_at_dist(world, tier, 820.0);
}

pub fn spawn_squad_at_dist(world: &mut World, tier: u8, ring_radius: f32) {
    #[cfg(feature = "allocation-profile")]
    let _timing = scope(Section::Spawn);
    let base_angle = rand::gen_range(0.0, std::f32::consts::TAU);
    spawn_squad_around_bosses(world, tier, ring_radius, base_angle, std::f32::consts::TAU);
}

/// Спавн отряда в одном из 8 секторов вокруг Босса (0..7).
/// Даёт Директору управление направлением атаки: окружение, отсечение путей, загон в угол.
pub fn spawn_squad_in_sector(world: &mut World, tier: u8, sector: usize) {
    #[cfg(feature = "allocation-profile")]
    let _timing = scope(Section::Spawn);
    let sector_idx = sector % 8;
    let center_angle = (sector_idx as f32) * std::f32::consts::TAU / 8.0
        + rand::gen_range(-0.12, 0.12);
    spawn_squad_around_bosses(world, tier, 820.0, center_angle, std::f32::consts::TAU / 8.0);
}

fn spawn_squad_around_bosses(world: &mut World, tier: u8, ring_radius: f32, center_angle: f32, arc_width: f32) {
    let mut target_storage = [(PRIMARY_BOSS_ID, Vec2::ZERO); MAX_BOSSES];
    let living = boss_target_positions(world, &mut target_storage);
    // Heroes spawn once and keep slot 1 for the existing target fallback logic.
    let hero_spawn = [(PRIMARY_BOSS_ID, living.first().map_or(world.bosses.boss_pos[0], |&(_, pos)| pos))];
    let targets = if tier >= 17 { &hero_spawn[..] } else { living };
    let count = get_squad_config(tier).count * targets.len();
    for &target in targets {
        spawn_squad_arc_at(world, tier, target, ring_radius, center_angle, arc_width, living);
    }
    if let Some(director) = world.directors.first_mut() {
        *director.total_mobs_spawned += count;
    }
}

pub const MIN_BOSS_MOB_SPAWN_DIST: f32 = 420.0;

/// Проверяет и корректирует координаты спавна моба так, чтобы он гарантированно не
/// появился внутри хитбокса или в непосредственной опасной зоне (< 420 px) от ЛЮБОГО живого босса.
fn find_safe_mob_spawn_pos(
    live_boss_positions: &[(u8, Vec2)],
    raw_pos: Vec2,
    target_boss_pos: Vec2,
    min_boss_distance: f32,
) -> Vec2 {
    let map_w = crate::core::MAP_WIDTH;
    let map_h = crate::core::MAP_HEIGHT;
    let margin = 35.0;

    let mut pos = Vec2::new(
        raw_pos.x.clamp(margin, map_w - margin),
        raw_pos.y.clamp(margin, map_h - margin),
    );

    if live_boss_positions.is_empty() {
        return pos;
    }

    let min_dist_sq = min_boss_distance * min_boss_distance;

    for _ in 0..4 {
        let mut conflict_found = false;
        for &(_, boss_p) in live_boss_positions {
            let diff = pos - boss_p;
            let dist_sq = diff.length_squared();
            if dist_sq < min_dist_sq {
                conflict_found = true;
                let dist = dist_sq.sqrt();
                let push_dir = if dist > 1.0 {
                    diff / dist
                } else {
                    let away = boss_p - target_boss_pos;
                    if away.length_squared() > 1.0 {
                        away.normalize()
                    } else {
                        let center = Vec2::new(map_w * 0.5, map_h * 0.5);
                        let center_dir = center - boss_p;
                        if center_dir.length_squared() > 1.0 {
                            center_dir.normalize()
                        } else {
                            Vec2::new(0.0, -1.0)
                        }
                    }
                };

                let mut candidate = boss_p + push_dir * min_boss_distance;
                let clamped_candidate = Vec2::new(
                    candidate.x.clamp(margin, map_w - margin),
                    candidate.y.clamp(margin, map_h - margin),
                );

                if clamped_candidate.distance_squared(boss_p) < min_dist_sq {
                    let perp = Vec2::new(-push_dir.y, push_dir.x);
                    let alt1 = boss_p + perp * min_boss_distance;
                    let alt2 = boss_p - perp * min_boss_distance;
                    let alt1_c = Vec2::new(alt1.x.clamp(margin, map_w - margin), alt1.y.clamp(margin, map_h - margin));
                    let alt2_c = Vec2::new(alt2.x.clamp(margin, map_w - margin), alt2.y.clamp(margin, map_h - margin));
                    candidate = if alt1_c.distance_squared(boss_p) >= alt2_c.distance_squared(boss_p) {
                        alt1_c
                    } else {
                        alt2_c
                    };
                } else {
                    candidate = clamped_candidate;
                }

                pos = candidate;
            }
        }
        if !conflict_found {
            break;
        }
    }

    pos
}

/// Спавн отряда дугой `arc_width` с центром в `center_angle`.
struct MobSpawnStats {
    tier: u8,
    stats: MobBaseStats,
    is_hero: bool,
    flat_armor: f32,
    phys_res: f32,
    base_hp: f32,
    base_speed: f32,
    base_damage: f32,
}

impl MobSpawnStats {
    fn new(world: &World, tier: u8, living: usize) -> Self {
        let stats = get_mob_base_stats(tier);
        let is_hero = tier >= 17;
        let coop_hp_mult = 1.0 + (living.saturating_sub(1) as f32) * 0.33;
        let hero_mult = if is_hero { 1.0 + (world.boss_player_count() as f32) * 1.0 } else { 1.0 };
        let (fury_lvl, carapace_lvl) = world.directors.first()
            .map_or((0, 0), |d| (d.grade_fury, d.grade_carapace));
        let flat_armor = stats.flat_armor + carapace_lvl as f32 * 2.5;
        let phys_res = (stats.phys_res + (carapace_lvl as f32 * 0.05)).min(0.70);
        let base_hp = stats.base_hp * coop_hp_mult * hero_mult;
        let base_speed = stats.base_spd * (1.0 + (fury_lvl as f32 * 0.06));
        let base_damage = stats.base_dmg * (1.0 + (fury_lvl as f32 * 0.12));
        Self { tier, stats, is_hero, flat_armor, phys_res, base_hp, base_speed, base_damage }
    }

    fn create(&self, id: usize, target_boss_id: Option<u8>, pos: Vec2, is_elite: bool) -> MobEntity {
        let mut hp = self.base_hp;
        let mut radius = self.stats.base_rad;
        let mut speed = self.base_speed;
        let mut damage = self.base_damage;
        if is_elite {
            hp *= 1.8;
            damage *= 1.35;
            radius *= 1.25;
            speed *= 1.1;
        }
        MobEntity {
            id,
            target_boss_id: target_boss_id,
            pos,
            vel: Vec2::ZERO,
            speed,
            health: Health::new(hp),
            resistances: Resistances {
                flat_armor: self.flat_armor,
                physical_res: self.phys_res,
                fire_res: self.stats.fire_res,
                ice_res: self.stats.ice_res,
                poison_res: if self.tier == 4 || self.tier == 7 || self.is_hero { 0.5 } else { 0.0 },
                holy_res: if self.stats.is_undead { -0.25 } else { 0.0 },
            },
            status: StatusEffects::default(),
            damage,
            tier: self.tier,
            radius,
            is_undead: self.stats.is_undead,
            is_elite,
            knockback_immune: self.stats.knockback_immune || self.is_hero,
            knockback_vel: Vec2::ZERO,
            attack_timer: 0.0,
            is_hero: self.is_hero,
            hero_enrage_timer: if self.is_hero { 60.0 } else { 0.0 },
            hero_skill_timers: [0.0; 4],
            attack_count: 0,
            has_duplicated: false,
            owner_hero_id: None,
            last_hit_boss_id: None,
        }
    }
}

fn spawn_squad_arc_at(
    world: &mut World,
    tier: u8,
    (target_boss_id, boss_pos): (u8, Vec2),
    ring_radius: f32,
    center_angle: f32,
    arc_width: f32,
    living: &[(u8, Vec2)],
) {
    let config = get_squad_config(tier);
    let spawn = MobSpawnStats::new(world, tier, living.len());

    for i in 0..config.count {
        let id = world.alloc_id();

        // Равномерно распределяем отряд внутри дуги (для полного круга — по всему кольцу)
        let t = (i as f32 + 0.5) / config.count as f32;
        let angle = center_angle + (t - 0.5) * arc_width;
        let offset = Vec2::new(angle.cos() * ring_radius, angle.sin() * ring_radius);
        let raw_spawn_pos = boss_pos + offset;

        // Гарантируем, что моб не появится в опасной близости от ЛЮБОГО живого босса
        let spawn_pos = find_safe_mob_spawn_pos(living, raw_spawn_pos, boss_pos, MIN_BOSS_MOB_SPAWN_DIST);
        let is_elite = !spawn.is_hero && rand::gen_range(0.0, 1.0) < 0.12;
        world.mobs.push(spawn.create(id, Some(target_boss_id), spawn_pos, is_elite));
    }
}

fn boss_target_positions<'a>(world: &World, positions: &'a mut [(u8, Vec2); MAX_BOSSES]) -> &'a [(u8, Vec2)] {
    let mut count = 0;
    for (slot, boss) in world.bosses.iter().enumerate().filter(|(_, boss)| boss.boss_health.is_alive()) {
        let id = if slot == 0 { PRIMARY_BOSS_ID } else { boss.id };
        positions[count] = (id, boss.boss_pos);
        count += 1;
    }
    &positions[..count]
}

/// Точечный спавн одного юнита в указанных координатах с возможностью форсировать статус элиты
pub fn spawn_single_mob_at_pos_with_elite(world: &mut World, tier: u8, pos: Vec2, force_elite: bool) {
    #[cfg(feature = "allocation-profile")]
    let _timing = scope(Section::Spawn);
    let map_w = crate::core::MAP_WIDTH;
    let map_h = crate::core::MAP_HEIGHT;
    let clamped_pos = Vec2::new(
        pos.x.clamp(20.0, map_w - 20.0),
        pos.y.clamp(20.0, map_h - 20.0),
    );
    let id = world.alloc_id();
    let spawn = MobSpawnStats::new(world, tier, world.living_boss_count());
    // Targeted spawns historically consume a roll for heroes too, unless elite is forced.
    let is_elite = (force_elite || rand::gen_range(0.0, 1.0) < 0.12) && !spawn.is_hero;
    world.mobs.push(spawn.create(id, None, clamped_pos, is_elite));

    if let Some(director) = world.directors.first_mut() {
        *director.total_mobs_spawned += 1;
    }
}

/// Точечный спавн одного юнита в указанных координатах (например, скелета от Алтаря Крови)
pub fn spawn_single_mob_at_pos(world: &mut World, tier: u8, pos: Vec2) {
    spawn_single_mob_at_pos_with_elite(world, tier, pos, false);
}

/// Спавн элитного стража (гарантированный золотой статус, усиленные HP и урон)
pub fn spawn_elite_guard_at_pos(world: &mut World, tier: u8, pos: Vec2) {
    spawn_single_mob_at_pos_with_elite(world, tier, pos, true);
}

#[cfg(test)]
mod tests {
    use glam::vec2;
    use super::*;

    #[test]
    fn squad_and_single_spawn_share_stats_and_preserve_their_rng_draws() {
        use crate::core::random::{Pcg32, with_game_rng};
        let pos = vec2(1000.0, 1000.0);
        for tier in 1..=18 {
            let mut squad = World::seeded(50, true);
            let mut single = World::seeded(50, true);
            for world in [&mut squad, &mut single] {
                world.directors.grade_fury[0] = 7;
                world.directors.grade_carapace[0] = 4;
                world.add_coop_boss(2, pos + vec2(100.0, 0.0), "ally", 0);
            }
            let count = get_squad_config(tier).count;
            for seed in [91, 307, 912] {
                squad.mobs.clear();
                single.mobs.clear();
                let mut expected = Pcg32::new(seed);
                let rolls: Vec<_> = (0..count).map(|_| expected.next_f64() < 0.12).collect();
                let next = expected.next_u32();
                let (_, mut squad_rng) = with_game_rng(Pcg32::new(seed), || {
                    spawn_squad_arc_at(&mut squad, tier, (1, pos), 300.0, 0.0, 1.0, &[(1, pos), (2, pos)]);
                });
                let (_, mut single_rng) = with_game_rng(Pcg32::new(seed), || {
                    for _ in 0..count { spawn_single_mob_at_pos(&mut single, tier, pos); }
                });
                assert_eq!(single_rng.next_u32(), next);
                assert_eq!(squad_rng.next_u32(), if tier >= 17 { Pcg32::new(seed).next_u32() } else { next });
                assert_eq!(squad.mobs.len(), count);
                for ((grouped, alone), rolled_elite) in squad.mobs.iter().zip(single.mobs.iter()).zip(rolls) {
                    assert_eq!(grouped.is_elite, rolled_elite && tier < 17);
                    assert_eq!(grouped.is_elite, alone.is_elite);
                    assert_eq!((grouped.health.max, grouped.damage, grouped.speed, grouped.radius),
                               (alone.health.max, alone.damage, alone.speed, alone.radius));
                    assert_eq!(grouped.resistances.flat_armor, alone.resistances.flat_armor);
                    assert_eq!(grouped.resistances.physical_res, alone.resistances.physical_res);
                    assert_eq!(grouped.hero_enrage_timer, alone.hero_enrage_timer);
                }
            }
        }

    }

    #[test]
    fn test_spawn_avoids_nearby_bosses() {
        let mut world = World::new();
        // Босс 1 в точке (1000, 1000)
        world.bosses.boss_pos[0] = Vec2::new(1000.0, 1000.0);
        world.bosses.boss_health[0].current = 1000.0;

        // Босс 2 в точке (1820, 1000) - ровно на расстоянии радиуса кольца спавна (820 px)!
        world.add_coop_boss(2, Vec2::new(1820.0, 1000.0), "Boss2".to_string(), 0);

        // Сырая точка спавна от Босса 1 строго по оси X в сторону Босса 2: (1000 + 820, 1000) = (1820, 1000)
        let raw_point = Vec2::new(1820.0, 1000.0);
        assert_eq!(raw_point.distance(world.bosses.boss_pos[1]), 0.0);

        // Безопасный спавн должен вытолкнуть моба минимум на 420 px от Босса 2
        let mut targets = [(PRIMARY_BOSS_ID, Vec2::ZERO); MAX_BOSSES];
        let living = boss_target_positions(&world, &mut targets);
        let safe_pos = find_safe_mob_spawn_pos(living, raw_point, world.bosses.boss_pos[0], MIN_BOSS_MOB_SPAWN_DIST);
        let dist_to_boss2 = safe_pos.distance(world.bosses.boss_pos[1]);
        let dist_to_boss1 = safe_pos.distance(world.bosses.boss_pos[0]);

        assert!(dist_to_boss2 >= MIN_BOSS_MOB_SPAWN_DIST - 1.0, "Моб слишком близко к Боссу 2: dist={}", dist_to_boss2);
        assert!(dist_to_boss1 >= MIN_BOSS_MOB_SPAWN_DIST - 1.0, "Моб слишком близко к Боссу 1: dist={}", dist_to_boss1);
    }
}
