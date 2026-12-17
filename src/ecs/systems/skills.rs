use glam::Vec2;
use crate::presentation::*;
#[cfg(feature = "allocation-profile")]
use crate::audit_timing::{Section, scope};
use crate::core::rand;
use crate::ecs::components::combat::{DamagePacket, DamageType, Faction};
use crate::ecs::components::inventory::{DamageSourceKind, WeaponType};
use crate::ecs::world::{AcidPoolEntity, ProjectileEntity, QueuedDamageDrain, World};

// A spatial cell is a broad phase: read only its position before touching mutable combat columns.
#[inline]
fn radial_position(mobs: &crate::ecs::mobs::VisibleMobs, slot: usize, center: Vec2, radius_sq: f32) -> Option<Vec2> {
    mobs.positions().get(slot).copied().filter(|pos| pos.distance_squared(center) < radius_sq)
}

type EnemyShot = (Vec2, usize, f32, DamageType, f32, f32, Option<WeaponType>);

#[derive(Default)]
pub(crate) struct SkillScratch {
    projectiles: Vec<ProjectileEntity>,
    acid_pools: Vec<AcidPoolEntity>,
    enemy_shots: Vec<EnemyShot>,
    nearby_mobs: Vec<usize>,
    altar_heal_pulses: Vec<Vec2>,
    altar_spawns: Vec<(Vec2, u8)>,
    hole_damage_events: Vec<(Vec2, f32, f32)>,
    hero: HeroScratch,
}

#[derive(Default)]
struct HeroScratch {
    hole_requests: Vec<BlackHoleSpawn>,
    clone_requests: Vec<(Vec2, usize)>,
    proj_requests: Vec<ProjSpawn>,
    cage_requests: Vec<Vec2>,
    absorb_gem_requests: Vec<(usize, Vec2)>,
    hero_heals: Vec<(usize, f32)>,
}

struct BlackHoleSpawn {
    owner_id: usize,
    target_pos: Vec2,
    orbit_dist: f32,
    init_angle: f32,
}

struct ProjSpawn {
    pos: Vec2,
    vel: Vec2,
    damage: f32,
    damage_type: DamageType,
    armor_pen: f32,
    pierce: u8,
    radius: f32,
    lifetime: f32,
}

/// Выбор ближайшей цели для направленных атак босса.
/// Находит ближайшего живого врага (моба) или разрушаемую структуру в радиусе max_range.
pub fn select_nearest_target(world: &World, boss_pos: Vec2, max_range: f32) -> Option<Vec2> {
    let mut nearest_target = None;
    let mut min_dist_sq = max_range * max_range;

    // 1. Поиск ближайшего живого противника через Spatial Grid O(1)
    let pad = Vec2::splat(max_range);
    let mobs = world.mobs.visible();
    let positions = mobs.positions();
    let health = mobs.health();
    world.spatial_grid.query_aabb_unique(boss_pos - pad, boss_pos + pad, |idx| {
        if let Some(&pos) = positions.get(idx)
            && health[idx].is_alive()
        {
            let d_sq = pos.distance_squared(boss_pos);
            if d_sq < min_dist_sq {
                min_dist_sq = d_sq;
                nearest_target = Some(pos);
            }
        }
    });

    // 2. Разрушаемые структуры (Алтари, Стены, Обелиски), если они ближе или рядом нет мобов
    let structures = &world.structures;
    for (slot, health) in structures.health.iter().enumerate() {
        if health.is_alive()
            && crate::content::structures::boss_can_damage_kind(structures.structure_type[slot], structures.is_active[slot])
        {
            let pos = structures.pos[slot];
            let d_sq = pos.distance_squared(boss_pos);
            if d_sq < min_dist_sq {
                min_dist_sq = d_sq;
                nearest_target = Some(pos);
            }
        }
    }

    nearest_target
}

/// Алиас для обратной совместимости
#[inline]
pub fn select_tactical_target(world: &World, boss_pos: Vec2, max_range: f32) -> Option<Vec2> {
    select_nearest_target(world, boss_pos, max_range)
}

/// Находит точку скопления вражеской массы (центр кластера) в пределах радиуса стрельбы.
/// Для AoE-оружий (Метеоры, Сингулярность, Разлом Бездны, Ядовитые споры) целится в ближайшее
/// наибольшее скопление противников без искусственных приоритетов.
pub fn select_cluster_density_target(world: &World, boss_pos: Vec2, max_range: f32, aoe_radius: f32) -> Option<Vec2> {
    if world.crowd_grid.is_active() {
        if let Some((coarse_center, _, _)) = world.crowd_grid.find_peak_density_cell(boss_pos, max_range, aoe_radius) {
            if world.spatial_grid.is_empty() {
                return Some(coarse_center);
            }

            // 2-шаговое Mean-Shift уточнение внутри окна AoE без единой аллокации:
            // Шаг 0 стягивает фокус с центра квадрата 128x128 на плотное ядро (в т.ч. на границах ячеек),
            // Шаг 1 точно центрирует круг поражения `aoe_radius` на центре масс мобов.
            let aoe_radius_sq = aoe_radius * aoe_radius;
            let expanded_rad = aoe_radius + world.crowd_grid.cell_size * 0.5;
            let mut center = coarse_center;
            let mobs = world.mobs.visible();
            let positions = mobs.positions();
            let health = mobs.health();

            for step in 0..2 {
                let (query_r, query_r_sq) = if step == 0 {
                    (expanded_rad, expanded_rad * expanded_rad)
                } else {
                    (aoe_radius, aoe_radius_sq)
                };
                let pad = Vec2::splat(query_r);
                let mut sum_pos = Vec2::ZERO;
                let mut count = 0.0f32;

                world.spatial_grid.query_aabb_unique(center - pad, center + pad, |m_idx| {
                    if let Some(&pos) = positions.get(m_idx)
                        && health[m_idx].is_alive()
                        && pos.distance_squared(center) <= query_r_sq
                    {
                        sum_pos += pos;
                        count += 1.0;
                    }
                });

                if count > 0.0 {
                    let refined = sum_pos / count;
                    if refined.distance(boss_pos) <= max_range + aoe_radius * 0.25 {
                        center = refined;
                    }
                }
            }

            return Some(center);
        }
    }

    select_nearest_target(world, boss_pos, max_range)
}

pub fn update_skills(world: &mut World, actor: usize, dt: f32) {
    update_skills_with_presentation(&mut NoPresentation, world, actor, dt)
}

pub fn update_skills_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, actor: usize, dt: f32) {
    #[cfg(feature = "allocation-profile")]
    let _timing = scope(Section::Skills);
    let boss_pos = world.bosses.boss_pos[actor];
    let cd_multiplier = world.bosses.boss_inventory[actor].get_cooldown_multiplier();
    let armor_pen = world.bosses.boss_inventory[actor].get_armor_penetration();
    let dmg_mult = world.bosses.boss_inventory[actor].get_damage_multiplier();
    let spd_mult = world.bosses.boss_inventory[actor].get_projectile_speed_multiplier();
    let aoe_mult = world.bosses.boss_inventory[actor].get_aoe_multiplier();
    let extra_proj = world.bosses.boss_inventory[actor].get_twin_prism_projectiles();
    let owner = world.bosses.id[actor];
    let owner_boss_id = Some(owner);

    // Вращение орбит для Шквала Лезвий, Бастиона Света и Орбитального Гримуара
    world.bosses.blade_squall_angle[actor] = (world.bosses.blade_squall_angle[actor] + dt * 6.0) % (std::f32::consts::PI * 2.0);
    world.bosses.light_bastion_angle[actor] = (world.bosses.light_bastion_angle[actor] + dt * 4.0) % (std::f32::consts::PI * 2.0);
    world.bosses.boss_inventory[actor].scriptures_orbit_angle = (world.bosses.boss_inventory[actor].scriptures_orbit_angle + dt * 4.5) % (std::f32::consts::PI * 2.0);

    // Пассивная перезарядка зарядов Астрального Савана / Савана Кровавого Императора
    let has_cloak = world.bosses.boss_inventory[actor].has_weapon(WeaponType::AstralCloak);
    let has_shroud = world.bosses.boss_inventory[actor].has_weapon(WeaponType::BloodEmperorShroud);
    if has_cloak || has_shroud {
        let max_charges = if has_shroud { 4 } else { 3 };
        let recharge_cd = if has_shroud { 6.0 } else { 10.0 };
        world.bosses.boss_inventory[actor].astral_cloak_timer += dt;
        if world.bosses.boss_inventory[actor].astral_cloak_timer >= recharge_cd {
            world.bosses.boss_inventory[actor].astral_cloak_timer = 0.0;
            if world.bosses.boss_inventory[actor].astral_cloak_charges < max_charges {
                world.bosses.boss_inventory[actor].astral_cloak_charges += 1;
                presentation.push_audio(if has_shroud { AudioEvent::BloodEmperorShroud } else { AudioEvent::AstralCloak });
            }
        }
    }

    // Выбор ближайшей цели для направленных атак босса (без тактических приоритетов)
    let tactical_target_pos = select_nearest_target(world, boss_pos, 380.0);
    // Кластерное наведение по центру массы толпы для разрушительных AoE атак
    let cluster_target_pos = select_cluster_density_target(world, boss_pos, 420.0, 130.0);

    let mut new_projectiles = std::mem::take(&mut world.scratch.skills.projectiles);
    let mut new_acid_pools = std::mem::take(&mut world.scratch.skills.acid_pools);
    let mut nearby_mobs = std::mem::take(&mut world.scratch.skills.nearby_mobs);
    let mut death_ray_fire = false;
    let mut death_ray_damage = 95.0 * dmg_mult;

    // This pass owns the weapon timers until it returns the inventory's buffer.
    let mut weapons = std::mem::take(&mut world.bosses.boss_inventory[actor].weapons);

    // 1. Обработка всех оружий в инвентаре босса
    for weapon in &mut weapons {
        weapon.cooldown_timer -= dt;
        if weapon.cooldown_timer <= 0.0 {
            weapon.cooldown_timer = weapon.base_cooldown * cd_multiplier;
            let effective_damage = weapon.damage * dmg_mult;

            // A full cooldown is not proof of an action. Ordinary casts
            // materialise a volley, pool or area pulse below. Deferred, charged
            // and continuous effects report at their real boundary instead.
            match weapon.kind {
                // 1.1 Клинок Ветра: веер из 4-6 клинков
                WeaponType::WindBlade => {
                    let count = 4 + (weapon.level / 2) as usize;
                    for i in 0..count {
                        let angle = (i as f32) * std::f32::consts::PI * 2.0 / (count as f32);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (320.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Physical,
                            armor_penetration: armor_pen,
                            lifetime: 0.75,
                            radius: 12.0,
                            pierce: 2,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::WindBlade),
                        });
                    }
                }

                // 1.2 Шквал Лезвий (ЭВОЛЮЦИЯ): непрерывный круговой вихрь клинков
                WeaponType::BladeSquall => {}

                // 1.3 Огненная Аура: волна огня в радиусе 125px
                WeaponType::FireAura => {
                    let aura_radius = 125.0 + (weapon.level as f32 * 5.0);
                    world.spatial_grid.query_nearby_into(boss_pos, aura_radius, &mut nearby_mobs);
                    for &idx in &nearby_mobs {
                        if radial_position(world.mobs.visible(), idx, boss_pos, aura_radius * aura_radius).is_some() {
                            let mob = world.mobs.row_mut(idx);
                            if !mob.resistances.is_immune_to(DamageType::Fire) {
                                mob.status.apply_burn_from(3.0, effective_damage * 0.4, owner_boss_id);
                            }
                            world.damage_queue.push(DamagePacket::mob(
                                Some(0),
                                idx,
                                mob.id,
                                effective_damage,
                                DamageType::Fire,
                                armor_pen,
                            ).with_owner(owner_boss_id));
                        }
                    }

                    // Аура наносит урон и разрушаемым Алтарям Крови
                    let structures = &world.structures;
                    for (slot, pos) in structures.pos.iter().enumerate() {
                        if pos.distance_squared(boss_pos) < (aura_radius + structures.radius[slot]).powi(2) {
                            world.damage_queue.push(DamagePacket::structure(
                                Some(0),
                                structures.id[slot],
                                effective_damage * 0.8,
                                DamageType::Fire,
                                armor_pen,
                            ).with_owner(owner_boss_id));
                        }
                    }

                    presentation.spawn_particles(boss_pos, 25, Tint::Orange, 150.0);
                }

                // 1.4 Пекло Преисподней (ЭВОЛЮЦИЯ): процентный урон по площади + взрыв трупов
                WeaponType::NetherBlaze => {
                    let aura_radius = 175.0;
                    world.spatial_grid.query_nearby_into(boss_pos, aura_radius, &mut nearby_mobs);
                    for &idx in &nearby_mobs {
                        if radial_position(world.mobs.visible(), idx, boss_pos, aura_radius * aura_radius).is_some() {
                            let mob = world.mobs.row_mut(idx);
                            let percent_dmg = mob.health.max * 0.10 + effective_damage;
                            if !mob.resistances.is_immune_to(DamageType::Fire) {
                                mob.status.apply_burn_from(4.0, effective_damage * 0.6, owner_boss_id);
                            }
                            world.damage_queue.push(DamagePacket::mob(
                                Some(0),
                                idx,
                                mob.id,
                                percent_dmg,
                                DamageType::Fire,
                                armor_pen + 0.25,
                            ).with_owner(owner_boss_id));
                        }
                    }

                    let structures = &world.structures;

                    for (slot, pos) in structures.pos.iter().enumerate() {

                        if pos.distance_squared(boss_pos) < (aura_radius + structures.radius[slot]).powi(2) {
                            world.damage_queue.push(DamagePacket::structure(
                                Some(0),
                                structures.id[slot],
                                effective_damage * 1.3,
                                DamageType::Fire,
                                armor_pen + 0.25,
                            ).with_owner(owner_boss_id));
                        }
                    }

                    presentation.spawn_particles(boss_pos, 45, Tint::Red, 190.0);
                }

                // 1.5 Скипетр Арканы: быстрые стрелы в тактическую цель
                WeaponType::ArcaneScepter => {
                    if let Some(target_pos) = tactical_target_pos {
                        let dir = (target_pos - boss_pos).normalize_or_zero();
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (420.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::True,
                            armor_penetration: 1.0,
                            lifetime: 0.75,
                            radius: 8.0,
                            pierce: 1 + (weapon.level / 3) as u8,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::ArcaneScepter),
                        });
                    }
                }

                // 1.6 Луч Смерти (ЭВОЛЮЦИЯ): прожигающий лазер через весь экран
                WeaponType::DeathRay => {
                    death_ray_fire = true;
                    death_ray_damage = effective_damage;
                }

                // 1.7 Святой Молот (ОРБИТАЛЬНЫЙ НАВЫК): непрерывно вращающиеся освященные молоты вокруг босса
                WeaponType::HolyHammer => {
                    presentation.spawn_particles(boss_pos, 8, Tint::Gold, 90.0);
                }

                // 1.8 Бастион Света (ЭВОЛЮЦИЯ, ОРБИТАЛЬНЫЙ НАВЫК): священные щиты с вампиризмом
                WeaponType::LightBastion => {
                    presentation.spawn_particles(boss_pos, 12, Tint::Gold, 110.0);
                }

                // 1.9 Ледяные Осколки: веер замедляющих кристаллов
                WeaponType::IceShards => {
                    let base_dir = if let Some(target_pos) = tactical_target_pos {
                        (target_pos - boss_pos).normalize_or_zero()
                    } else {
                        Vec2::X
                    };

                    let count = 4;
                    for i in 0..count {
                        let offset_angle = ((i as f32) - 1.5) * 0.22;
                        let sin = offset_angle.sin();
                        let cos = offset_angle.cos();
                        let dir = Vec2::new(base_dir.x * cos - base_dir.y * sin, base_dir.x * sin + base_dir.y * cos);

                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (350.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Ice,
                            armor_penetration: armor_pen,
                            lifetime: 0.85,
                            radius: 9.0,
                            pierce: 2,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::IceShards),
                        });
                    }
                }

                // 1.10 Ледниковая Буря (ЭВОЛЮЦИЯ): кольцо заморозки
                WeaponType::BlizzardStorm => {
                    let radius = 220.0;
                    world.spatial_grid.query_nearby_into(boss_pos, radius, &mut nearby_mobs);
                    for &idx in &nearby_mobs {
                        if radial_position(world.mobs.visible(), idx, boss_pos, radius * radius).is_some() {
                            let mob = world.mobs.row_mut(idx);
                            if !mob.resistances.is_immune_to(DamageType::Ice) {
                                mob.status.apply_freeze(2.0);
                            }
                            world.damage_queue.push(DamagePacket::mob(
                                Some(0),
                                idx,
                                mob.id,
                                effective_damage,
                                DamageType::Ice,
                                armor_pen,
                            ).with_owner(owner_boss_id));
                        }
                    }

                    let structures = &world.structures;

                    for (slot, pos) in structures.pos.iter().enumerate() {

                        if pos.distance_squared(boss_pos) < (radius + structures.radius[slot]).powi(2) {
                            world.damage_queue.push(DamagePacket::structure(
                                Some(0),
                                structures.id[slot],
                                effective_damage,
                                DamageType::Ice,
                                armor_pen,
                            ).with_owner(owner_boss_id));
                        }
                    }

                    presentation.spawn_particles(boss_pos, 40, Tint::SkyBlue, 160.0);
                }

                // 1.11 Чумные Сферы: кислотные лужи на земле
                WeaponType::PoisonOrbs => {
                    let offset = if let Some(target_pos) = cluster_target_pos {
                        (target_pos - boss_pos).clamp_length_max(190.0)
                    } else {
                        Vec2::new(rand::gen_range(-100.0, 100.0), rand::gen_range(-100.0, 100.0))
                    };
                    new_acid_pools.push(AcidPoolEntity { id: 0,
                        pos: boss_pos + offset,
                        radius: 70.0,
                        lifetime: 4.5,
                        dps: effective_damage * 0.7,
                        corrosive: false,
                        is_director_source: false,
                        owner_boss_id,
                    });
                }

                // 1.12 Токсичный Мор (ЭВОЛЮЦИЯ): огромные разъедающие лужи кислоты
                WeaponType::ToxicPestilence => {
                    for _ in 0..2 {
                        let offset = Vec2::new(rand::gen_range(-160.0, 160.0), rand::gen_range(-160.0, 160.0));
                        new_acid_pools.push(AcidPoolEntity { id: 0,
                            pos: boss_pos + offset,
                            radius: 100.0,
                            lifetime: 6.0,
                            dps: effective_damage,
                            corrosive: true,
                            is_director_source: false,
                            owner_boss_id,
                        });
                    }
                }

                // 1.13 Топор Палача: тяжелые рассекающие секиры
                WeaponType::ExecutionerAxe => {
                    let count = 2 + (weapon.level / 3) as usize;
                    for i in 0..count {
                        let angle = (i as f32) * std::f32::consts::PI * 2.0 / (count as f32);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (310.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Physical,
                            armor_penetration: armor_pen + 0.15,
                            lifetime: 1.8,
                            radius: 14.0,
                            pierce: 4,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::ExecutionerAxe),
                        });
                    }
                }

                // 1.14 Вихревой Секач (ЭВОЛЮЦИЯ): 6 гигантских секачей
                WeaponType::WhirlwindCleaver => {
                    let count = 6;
                    for i in 0..count {
                        let angle = (i as f32) * std::f32::consts::PI * 2.0 / (count as f32);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (380.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Physical,
                            armor_penetration: armor_pen + 0.35,
                            lifetime: 2.2,
                            radius: 18.0,
                            pierce: 8,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::WhirlwindCleaver),
                        });
                    }
                }

                // 1.15 Небесный Лук: залпы святых стрел по тактическим целям
                WeaponType::CelestialBow => {
                    let base_dir = if let Some(target_pos) = tactical_target_pos {
                        (target_pos - boss_pos).normalize_or_zero()
                    } else {
                        Vec2::X
                    };

                    let count = 3 + (weapon.level / 3) as usize;
                    for i in 0..count {
                        let spread = ((i as f32) - (count as f32 - 1.0) / 2.0) * 0.15;
                        let sin = spread.sin();
                        let cos = spread.cos();
                        let dir = Vec2::new(base_dir.x * cos - base_dir.y * sin, base_dir.x * sin + base_dir.y * cos);

                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (440.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Holy,
                            armor_penetration: armor_pen + 0.20,
                            lifetime: 0.80,
                            radius: 10.0,
                            pierce: 3,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::CelestialBow),
                        });
                    }
                }

                // 1.16 Звездопадный Залп (ЭВОЛЮЦИЯ): 8 пронзающих звездных стрел
                WeaponType::StarfallBarrage => {
                    let base_dir = if let Some(target_pos) = tactical_target_pos {
                        (target_pos - boss_pos).normalize_or_zero()
                    } else {
                        Vec2::X
                    };

                    let count = 8;
                    for i in 0..count {
                        let spread = ((i as f32) - 3.5) * 0.18;
                        let sin = spread.sin();
                        let cos = spread.cos();
                        let dir = Vec2::new(base_dir.x * cos - base_dir.y * sin, base_dir.x * sin + base_dir.y * cos);

                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (620.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Holy,
                            armor_penetration: armor_pen + 0.40,
                            lifetime: 2.2,
                            radius: 13.0,
                            pierce: 6,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::StarfallBarrage),
                        });
                    }
                    presentation.spawn_particles(boss_pos, 25, Tint::Gold, 180.0);
                }

                // 1.17 Грозовая Сфера: молниевые разряды
                WeaponType::ThunderOrb => {
                    let count = 2 + (weapon.level / 3) as usize;
                    for i in 0..count {
                        let angle = (i as f32) * std::f32::consts::PI * 2.0 / (count as f32) + rand::gen_range(-0.3, 0.3);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (420.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::True,
                            armor_penetration: 1.0,
                            lifetime: 1.6,
                            radius: 12.0,
                            pierce: 3,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::ThunderOrb),
                        });
                    }
                }

                // 1.18 Гнев Грозы (ЭВОЛЮЦИЯ): каскад молний по арене
                WeaponType::ThunderstormWrath => {
                    let count = 6;
                    for _ in 0..count {
                        let offset = Vec2::new(rand::gen_range(-350.0, 350.0), rand::gen_range(-350.0, 350.0));
                        let strike_pos = boss_pos + offset;
                        presentation.spawn_particles(strike_pos, 30, Tint::Yellow, 220.0);
                        presentation.spawn_particles(strike_pos, 15, Tint::White, 260.0);

                        world.spatial_grid.query_nearby_into(strike_pos, 120.0, &mut nearby_mobs);
                        for &idx in &nearby_mobs {
                            if radial_position(world.mobs.visible(), idx, strike_pos, 120.0 * 120.0).is_some() {
                                let mob = world.mobs.row_mut(idx);
                                mob.status.apply_freeze(1.0); // шоковый стан
                                world.damage_queue.push(DamagePacket::mob(
                                    Some(0),
                                    idx,
                                    mob.id,
                                    effective_damage,
                                    DamageType::True,
                                    1.0,
                                ).with_owner(owner_boss_id));
                            }
                        }
                    }
                }

                // 1.19 Кровавые Кинжалы: быстрые серии клинков
                WeaponType::BloodDaggers => {
                    let base_dir = if let Some(target_pos) = tactical_target_pos {
                        (target_pos - boss_pos).normalize_or_zero()
                    } else {
                        Vec2::X
                    };

                    let count = 3 + (weapon.level / 3) as usize;
                    for i in 0..count {
                        let spread = ((i as f32) - (count as f32 - 1.0) / 2.0) * 0.12;
                        let sin = spread.sin();
                        let cos = spread.cos();
                        let dir = Vec2::new(base_dir.x * cos - base_dir.y * sin, base_dir.x * sin + base_dir.y * cos);

                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (380.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Physical,
                            armor_penetration: armor_pen,
                            lifetime: 0.75,
                            radius: 8.0,
                            pierce: 1,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::BloodDaggers),
                        });
                    }
                }

                // 1.20 Кровавая Жатва (ЭВОЛЮЦИЯ): веер кинжалов с вампиризмом
                WeaponType::BloodHarvest => {
                    let count = 8 + weapon.bonus_projectiles as usize;
                    for i in 0..count {
                        let angle = (i as f32) * std::f32::consts::PI * 2.0 / (count as f32);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (420.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Physical,
                            armor_penetration: armor_pen + 0.25,
                            lifetime: 0.80,
                            radius: 10.0,
                            pierce: 4,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::BloodHarvest),
                        });
                    }
                }

                // 1.21 Гравитационная Сфера (Черная Дыра): притягивает мобов и взрывается
                WeaponType::SingularityOrb => {
                    let base_dir = if let Some(target_pos) = cluster_target_pos {
                        (target_pos - boss_pos).normalize_or_zero()
                    } else {
                        Vec2::X
                    };

                    new_projectiles.push(ProjectileEntity {
                        id: 0,
                        pos: boss_pos,
                        prev_pos: boss_pos,
                        vel: base_dir * (220.0 * spd_mult),
                        damage: effective_damage,
                        damage_type: DamageType::True,
                        armor_penetration: 0.8,
                        lifetime: 1.1,
                        radius: 18.0,
                        pierce: 10,
                        faction: Faction::Boss,
                        owner_boss_id,
                        homing_strength: 0.0,
                        source_weapon: Some(WeaponType::SingularityOrb),
                    });
                }

                // 1.22 Горизонт Событий (ЭВОЛЮЦИЯ): червоточина с притяжением и молниями
                WeaponType::EventHorizon => {
                    let count = 2 + weapon.bonus_projectiles as usize;
                    for i in 0..count {
                        let angle = (i as f32) * std::f32::consts::PI * 2.0 / (count as f32);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (220.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::True,
                            armor_penetration: 1.0,
                            lifetime: 1.2,
                            radius: 28.0,
                            pierce: 20,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::EventHorizon),
                        });
                    }
                }

                // 1.23 Цепной Ледяной Шар: отскакивает и замораживает
                WeaponType::ChainFrost => {
                    let base_dir = if let Some(target_pos) = tactical_target_pos {
                        (target_pos - boss_pos).normalize_or_zero()
                    } else {
                        Vec2::X
                    };
                    let count = 1 + weapon.bonus_projectiles as usize;
                    for i in 0..count {
                        let offset_angle = ((i as f32) - (count as f32 - 1.0) * 0.5) * 0.2;
                        let sin = offset_angle.sin();
                        let cos = offset_angle.cos();
                        let dir = Vec2::new(base_dir.x * cos - base_dir.y * sin, base_dir.x * sin + base_dir.y * cos);

                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (340.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Ice,
                            armor_penetration: armor_pen,
                            lifetime: 1.0,
                            radius: 12.0,
                            pierce: 6,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::ChainFrost),
                        });
                    }
                }

                // 1.24 Абсолютный Ноль (ЭВОЛЮЦИЯ): каскад ледяных сфер
                WeaponType::AbsoluteZero => {
                    let count = 4 + weapon.bonus_projectiles as usize;
                    for i in 0..count {
                        let angle = (i as f32) * std::f32::consts::PI * 2.0 / (count as f32);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (360.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Ice,
                            armor_penetration: armor_pen + 0.3,
                            lifetime: 1.0,
                            radius: 16.0,
                            pierce: 12,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::AbsoluteZero),
                        });
                    }
                }

                // 1.25 Кровавый Гиперлуч: огненный пробивающий луч
                WeaponType::BrimstoneRay => {
                    let base_dir = if let Some(target_pos) = tactical_target_pos {
                        (target_pos - boss_pos).normalize_or_zero()
                    } else {
                        Vec2::X
                    };
                    new_projectiles.push(ProjectileEntity {
                        id: 0,
                        pos: boss_pos,
                        prev_pos: boss_pos,
                        vel: base_dir * (550.0 * spd_mult),
                        damage: effective_damage,
                        damage_type: DamageType::Fire,
                        armor_penetration: 0.5,
                        lifetime: 0.65,
                        radius: 20.0,
                        pierce: 15,
                        faction: Faction::Boss,
                        owner_boss_id,
                        homing_strength: 0.0,
                        source_weapon: Some(WeaponType::BrimstoneRay),
                    });
                }

                // 1.26 Инфернальный Катаклизм (ЭВОЛЮЦИЯ): 4 крестовых плазменных луча
                WeaponType::InfernalCataclysm => {
                    let count = 4;
                    for i in 0..count {
                        let angle = (i as f32) * std::f32::consts::PI * 0.5;
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (650.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Fire,
                            armor_penetration: 0.75,
                            lifetime: 1.8,
                            radius: 24.0,
                            pierce: 25,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::InfernalCataclysm),
                        });
                    }
                }

                // 1.27 Рой Микроракет: самонаводящиеся ракеты
                WeaponType::MissileSwarm => {
                    let base_dir = if let Some(target_pos) = tactical_target_pos {
                        (target_pos - boss_pos).normalize_or_zero()
                    } else {
                        Vec2::X
                    };
                    let count = 4 + weapon.bonus_projectiles as usize;
                    for i in 0..count {
                        let spread = ((i as f32) - (count as f32 - 1.0) * 0.5) * 0.35 + rand::gen_range(-0.1, 0.1);
                        let sin = spread.sin();
                        let cos = spread.cos();
                        let dir = Vec2::new(base_dir.x * cos - base_dir.y * sin, base_dir.x * sin + base_dir.y * cos);
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (360.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Physical,
                            armor_penetration: armor_pen + 0.25,
                            lifetime: 2.2,
                            radius: 11.0,
                            pierce: 2,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 7.5,
                            source_weapon: Some(WeaponType::MissileSwarm),
                        });
                    }
                }

                // 1.28 Осада Судного Дня (ЭВОЛЮЦИЯ): ураганный залп кассетных ракет
                WeaponType::DoomsdayBarrage => {
                    let base_dir = if let Some(target_pos) = tactical_target_pos {
                        (target_pos - boss_pos).normalize_or_zero()
                    } else {
                        Vec2::X
                    };
                    let count = 8 + weapon.bonus_projectiles as usize;
                    for i in 0..count {
                        let spread = ((i as f32) - (count as f32 - 1.0) * 0.5) * 0.28 + rand::gen_range(-0.12, 0.12);
                        let sin = spread.sin();
                        let cos = spread.cos();
                        let dir = Vec2::new(base_dir.x * cos - base_dir.y * sin, base_dir.x * sin + base_dir.y * cos);
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (420.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Physical,
                            armor_penetration: armor_pen + 0.50,
                            lifetime: 2.5,
                            radius: 15.0,
                            pierce: 4,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 9.5,
                            source_weapon: Some(WeaponType::DoomsdayBarrage),
                        });
                    }
                    presentation.spawn_particles(boss_pos, 25, Tint::Red, 180.0);
                }

                // 1.29 Цепная Молния (Static Arc): дуговые разряды молнии
                WeaponType::ChainLightning => {
                    let count = 3 + weapon.bonus_projectiles as usize;
                    for _ in 0..count {
                        let base_dir = if let Some(target_pos) = tactical_target_pos {
                            let jitter: f32 = rand::gen_range(-0.4, 0.4);
                            let raw_dir = (target_pos - boss_pos).normalize_or_zero();
                            Vec2::new(raw_dir.x * jitter.cos() - raw_dir.y * jitter.sin(), raw_dir.x * jitter.sin() + raw_dir.y * jitter.cos())
                        } else {
                            let angle = rand::gen_range(0.0, std::f32::consts::PI * 2.0);
                            Vec2::new(angle.cos(), angle.sin())
                        };
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: base_dir * (500.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::True,
                            armor_penetration: 0.50,
                            lifetime: 1.6,
                            radius: 12.0,
                            pierce: 4,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::ChainLightning),
                        });
                    }
                }

                // 1.30 Гнев Бури (ЭВОЛЮЦИЯ): сокрушительный грозовой разряд
                WeaponType::StormGodWrath => {
                    let count = 8 + weapon.bonus_projectiles as usize;
                    for i in 0..count {
                        let angle = (i as f32) * std::f32::consts::PI * 2.0 / (count as f32);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (580.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::True,
                            armor_penetration: 0.80,
                            lifetime: 2.0,
                            radius: 16.0,
                            pierce: 8,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::StormGodWrath),
                        });
                    }
                    presentation.spawn_particles(boss_pos, 30, Tint::SkyBlue, 220.0);
                }

                // 1.31 Священный Колокол: резонансный набат
                WeaponType::DivineBell => {
                    let radius = 240.0;
                    world.spatial_grid.query_nearby_into(boss_pos, radius, &mut nearby_mobs);
                    for &idx in &nearby_mobs {
                        if let Some(pos) = radial_position(world.mobs.visible(), idx, boss_pos, radius * radius) {
                            let mob = world.mobs.row_mut(idx);
                            let push_dir = (pos - boss_pos).normalize_or_zero();
                            if !mob.knockback_immune {
                                *mob.knockback_vel += push_dir * 180.0;
                            }
                            world.damage_queue.push(DamagePacket::mob(
                                Some(0),
                                idx,
                                mob.id,
                                effective_damage,
                                DamageType::Holy,
                                armor_pen + 0.35,
                            ).with_owner(owner_boss_id));
                        }
                    }
                    presentation.spawn_particles(boss_pos, 25, Tint::Gold, 200.0);
                }

                // 1.32 Аура Собора (ЭВОЛЮЦИЯ): священный хор, очищающий все вокруг
                WeaponType::CathedralAura => {
                    let radius = 340.0;
                    world.spatial_grid.query_nearby_into(boss_pos, radius, &mut nearby_mobs);
                    for &idx in &nearby_mobs {
                        if radial_position(world.mobs.visible(), idx, boss_pos, radius * radius).is_some() {
                            world.damage_queue.push(DamagePacket::mob(
                                Some(0),
                                idx,
                                world.mobs.visible().ids()[idx],
                                effective_damage,
                                DamageType::Holy,
                                armor_pen + 0.60,
                            ).with_owner(owner_boss_id));
                        }
                    }
                    presentation.spawn_particles(boss_pos, 35, Tint::CathedralAura, 300.0);
                }

                // 1.33 Голодные Призраки: стая духов, проходящих сквозь стены и врагов
                WeaponType::SoulPhantoms => {
                    let count = 3 + weapon.bonus_projectiles as usize;
                    for _ in 0..count {
                        let angle = rand::gen_range(0.0, std::f32::consts::PI * 2.0);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (320.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::True,
                            armor_penetration: 0.40,
                            lifetime: 2.8,
                            radius: 14.0,
                            pierce: 5,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::SoulPhantoms),
                        });
                    }
                }

                // 1.34 Вопль Банши (ЭВОЛЮЦИЯ): 7 призраков Бездны
                WeaponType::BansheeWail => {
                    let count = 7 + weapon.bonus_projectiles as usize;
                    for i in 0..count {
                        let angle = (i as f32) * std::f32::consts::PI * 2.0 / (count as f32);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (360.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::True,
                            armor_penetration: 0.70,
                            lifetime: 3.5,
                            radius: 18.0,
                            pierce: 12,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::BansheeWail),
                        });
                    }
                    presentation.spawn_particles(boss_pos, 40, Tint::BansheeWail, 240.0);
                }

                // 1.35 Орбитальные Бастионы (ОРБИТАЛЬНЫЙ НАВЫК): непрерывно вращающиеся защитные бастионы
                WeaponType::AegisOrbiters => {
                    presentation.spawn_particles(boss_pos, 10, Tint::AegisOrbiters, 110.0);
                }

                // 1.36 Несокрушимая Крепость (ЭВОЛЮЦИЯ, ОРБИТАЛЬНЫЙ НАВЫК): гигантские крепостные щиты с защитным полем
                WeaponType::InvincibleBastion => {
                    presentation.spawn_particles(boss_pos, 18, Tint::InvincibleBastion, 130.0);
                }

                // 1.37 Падающее Светило: падающий метеорит с колоссальным взрывом
                WeaponType::FallingLuminary => {
                    let target = cluster_target_pos.unwrap_or(boss_pos + Vec2::new(rand::gen_range(-150.0, 150.0), rand::gen_range(-150.0, 150.0)));
                    let dir = (target - boss_pos).normalize_or_zero();
                    new_projectiles.push(ProjectileEntity {
                        id: 0,
                        pos: boss_pos,
                        prev_pos: boss_pos,
                        vel: dir * (400.0 * spd_mult),
                        damage: effective_damage,
                        damage_type: DamageType::Fire,
                        armor_penetration: 0.50,
                        lifetime: 1.5,
                        radius: 24.0,
                        pierce: 1,
                        faction: Faction::Boss,
                        owner_boss_id,
                        homing_strength: 0.0,
                        source_weapon: Some(WeaponType::FallingLuminary),
                    });
                }

                // 1.38 Шторм Армагеддона (ЭВОЛЮЦИЯ): 5 метеоритов
                WeaponType::ArmageddonStorm => {
                    let count = 5 + weapon.bonus_projectiles as usize;
                    for _ in 0..count {
                        let offset = Vec2::new(rand::gen_range(-300.0, 300.0), rand::gen_range(-300.0, 300.0));
                        let target = boss_pos + offset;
                        let dir = (target - boss_pos).normalize_or_zero();
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (450.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Fire,
                            armor_penetration: 0.75,
                            lifetime: 1.6,
                            radius: 28.0,
                            pierce: 1,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::ArmageddonStorm),
                        });
                    }
                    presentation.spawn_particles(boss_pos, 40, Tint::Orange, 260.0);
                }

                // 1.39 Разрыв Бездны: космическая воронка, притягивающая врагов
                WeaponType::VoidRift => {
                    let base_dir = if let Some(target_pos) = cluster_target_pos {
                        (target_pos - boss_pos).normalize_or_zero()
                    } else {
                        Vec2::X
                    };
                    new_projectiles.push(ProjectileEntity {
                        id: 0,
                        pos: boss_pos,
                        prev_pos: boss_pos,
                        vel: base_dir * (260.0 * spd_mult),
                        damage: effective_damage,
                        damage_type: DamageType::True,
                        armor_penetration: 0.70,
                        lifetime: 2.5,
                        radius: 20.0,
                        pierce: 15,
                        faction: Faction::Boss,
                        owner_boss_id,
                        homing_strength: 0.0,
                        source_weapon: Some(WeaponType::VoidRift),
                    });
                }

                // 1.40 Коллапс Сверхновой (ЭВОЛЮЦИЯ): черная дыра взрывается каскадом сингулярностей
                WeaponType::SingularityCollapse => {
                    let count = 4 + weapon.bonus_projectiles as usize;
                    for i in 0..count {
                        let angle = (i as f32) * std::f32::consts::PI * 2.0 / (count as f32);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos,
                            prev_pos: boss_pos,
                            vel: dir * (280.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::True,
                            armor_penetration: 0.95,
                            lifetime: 3.0,
                            radius: 26.0,
                            pierce: 25,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::SingularityCollapse),
                        });
                    }
                    presentation.spawn_particles(boss_pos, 50, Tint::Magenta, 320.0);
                }

                // 1.41 Орбитальный Гримуар (ОРБИТАЛЬНЫЙ НАВЫК): священные фолианты непрерывно кружатся вокруг босса
                WeaponType::SacredScriptures => {
                    presentation.spawn_particles(boss_pos, 16, Tint::Gold, 100.0);
                }

                // 1.42 Инфернальная Литургия (ЭВОЛЮЦИЯ, ОРБИТАЛЬНЫЙ НАВЫК): пылающие адские скрижали
                WeaponType::InfernalLiturgy => {
                    presentation.spawn_particles(boss_pos, 28, Tint::Orange, 125.0);
                }

                // 1.43 Клинок Веры: крестообразный бумеранг, прорезающий ряды врагов и возвращающийся назад
                WeaponType::FaithBoomerang => {
                    let base_dir = tactical_target_pos
                        .map(|tp| (tp - boss_pos).normalize_or_zero())
                        .unwrap_or(Vec2::new(1.0, 0.0));
                    let count = 1 + weapon.bonus_projectiles as usize + extra_proj;
                    for i in 0..count {
                        let spread = if count > 1 {
                            (i as f32 - (count - 1) as f32 / 2.0) * 0.25
                        } else { 0.0 };
                        let angle = base_dir.y.atan2(base_dir.x) + spread;
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos + dir * 25.0,
                            prev_pos: boss_pos + dir * 25.0,
                            vel: dir * (360.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Physical,
                            armor_penetration: armor_pen + 0.30,
                            lifetime: 2.8,
                            radius: 17.0 * aoe_mult,
                            pierce: 25,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::FaithBoomerang),
                        });
                    }
                }

                // 1.44 Небесный Вердикт (ЭВОЛЮЦИЯ): 4 священных клинка во все стороны с гарантированным критом
                WeaponType::HeavenlyJudgment => {
                    let count = 4 + weapon.bonus_projectiles as usize + extra_proj;
                    for i in 0..count {
                        let angle = (i as f32) * std::f32::consts::PI * 2.0 / (count as f32);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos + dir * 30.0,
                            prev_pos: boss_pos + dir * 30.0,
                            vel: dir * (420.0 * spd_mult),
                            damage: effective_damage * 1.4,
                            damage_type: DamageType::Holy,
                            armor_penetration: armor_pen + 0.50,
                            lifetime: 3.2,
                            radius: 24.0 * aoe_mult,
                            pierce: 99,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::HeavenlyJudgment),
                        });
                    }
                    presentation.spawn_particles(boss_pos, 40, Tint::Yellow, 260.0);
                }

                // 1.45 Осквернённая Чаша: бросок кубка с разливающейся лужей священного пламени
                WeaponType::CursedChalice => {
                    let count = 1 + weapon.bonus_projectiles as usize + extra_proj;
                    for _ in 0..count {
                        let offset = if let Some(target_pos) = cluster_target_pos {
                            let jitter = Vec2::new(crate::core::rand::gen_range(-40.0, 40.0), crate::core::rand::gen_range(-40.0, 40.0));
                            (target_pos - boss_pos + jitter).clamp_length_max(320.0)
                        } else {
                            Vec2::new(crate::core::rand::gen_range(-140.0, 140.0), crate::core::rand::gen_range(-140.0, 140.0))
                        };
                        new_acid_pools.push(AcidPoolEntity { id: 0,
                            pos: boss_pos + offset,
                            radius: 65.0 * aoe_mult,
                            lifetime: 4.5,
                            dps: effective_damage * 0.85,
                            corrosive: false,
                            is_director_source: false,
                            owner_boss_id,
                        });
                    }
                }

                // 1.46 Кровавый Потоп (ЭВОЛЮЦИЯ): каскад огромных кровавых гейзеров с вампиризмом
                WeaponType::BloodDeluge => {
                    let count = 2 + weapon.bonus_projectiles as usize + extra_proj;
                    for _ in 0..count {
                        let offset = if let Some(target_pos) = cluster_target_pos {
                            let jitter = Vec2::new(crate::core::rand::gen_range(-60.0, 60.0), crate::core::rand::gen_range(-60.0, 60.0));
                            (target_pos - boss_pos + jitter).clamp_length_max(380.0)
                        } else {
                            Vec2::new(crate::core::rand::gen_range(-180.0, 180.0), crate::core::rand::gen_range(-180.0, 180.0))
                        };
                        new_acid_pools.push(AcidPoolEntity { id: 0,
                            pos: boss_pos + offset,
                            radius: 110.0 * aoe_mult,
                            lifetime: 6.5,
                            dps: effective_damage * 1.25,
                            corrosive: true,
                            is_director_source: false,
                            owner_boss_id,
                        });
                    }
                    world.bosses.boss_health[actor].heal(effective_damage * 0.15);
                    presentation.spawn_particles(boss_pos, 30, Tint::Red, 200.0);
                }

                // 1.47–1.48 Аура Вампиризма и Пиршество Душ лечат после разрешения очереди.
                WeaponType::VampiricAura | WeaponType::SoulFeast => {
                    let (radius, damage, ratio, cap, particles, color) = if weapon.kind == WeaponType::SoulFeast {
                        // The evolved hit dealt 1.4× base damage and healed 25% of base at full HP.
                        (230.0, effective_damage * 1.4, 0.25 / 1.4, 95.0, 45, Tint::DarkPurple)
                    } else {
                        (140.0 + weapon.level as f32 * 10.0, effective_damage, 0.12, 45.0, 18, Tint::Purple)
                    };
                    let aura_radius = radius * aoe_mult;
                    world.spatial_grid.query_nearby_into(boss_pos, aura_radius, &mut nearby_mobs);
                    let start = world.damage_queue.len();
                    let mobs = world.mobs.visible();
                    for &idx in &nearby_mobs {
                        if radial_position(mobs, idx, boss_pos, aura_radius * aura_radius).is_some() {
                            world.damage_queue.push(DamagePacket::mob(
                                Some(0),
                                idx,
                                mobs.ids()[idx],
                                damage,
                                DamageType::True,
                                1.0,
                            ).with_owner(owner_boss_id));
                        }
                    }
                    let end = world.damage_queue.len();
                    if start < end {
                        world.scratch.damage_drains.push(QueuedDamageDrain {
                            packets: start..end, owner, ratio, cap, healing: 0.0,
                        });
                    }
                    presentation.spawn_particles(boss_pos, particles, color, aura_radius);
                }

                // 1.49 Руническая Призма: рикошетящие лучи-осколки
                WeaponType::RunicPrism => {
                    let count = 2 + weapon.bonus_projectiles as usize + extra_proj;
                    let base_angle = crate::core::rand::gen_range(0.0, std::f32::consts::PI * 2.0);
                    for i in 0..count {
                        let angle = base_angle + (i as f32 * std::f32::consts::PI * 2.0 / count as f32);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos + dir * 25.0,
                            prev_pos: boss_pos + dir * 25.0,
                            vel: dir * (340.0 * spd_mult),
                            damage: effective_damage,
                            damage_type: DamageType::Holy,
                            armor_penetration: armor_pen + 0.35,
                            lifetime: 1.1,
                            radius: 14.0 * aoe_mult,
                            pierce: 6,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::RunicPrism),
                        });
                    }
                }

                // 1.50 Искривление Пространства (ЭВОЛЮЦИЯ): каскад расщепляющихся призм с чистым уроном
                WeaponType::SpatialShatter => {
                    let count = 4 + weapon.bonus_projectiles as usize + extra_proj;
                    let base_angle = crate::core::rand::gen_range(0.0, std::f32::consts::PI * 2.0);
                    for i in 0..count {
                        let angle = base_angle + (i as f32 * std::f32::consts::PI * 2.0 / count as f32);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        new_projectiles.push(ProjectileEntity {
                            id: 0,
                            pos: boss_pos + dir * 30.0,
                            prev_pos: boss_pos + dir * 30.0,
                            vel: dir * (380.0 * spd_mult),
                            damage: effective_damage * 1.35,
                            damage_type: DamageType::True,
                            armor_penetration: 1.0,
                            lifetime: 1.1,
                            radius: 18.0 * aoe_mult,
                            pierce: 16,
                            faction: Faction::Boss,
                            owner_boss_id,
                            homing_strength: 0.0,
                            source_weapon: Some(WeaponType::SpatialShatter),
                        });
                    }
                    presentation.spawn_particles(boss_pos, 35, Tint::SkyBlue, 250.0);
                }

                // 1.51 Столп Бездны: вертикальный карающий луч Бездны
                WeaponType::AbyssalBeam => {
                    let count = 1 + weapon.bonus_projectiles as usize + extra_proj;
                    for _ in 0..count {
                        let target = tactical_target_pos.unwrap_or_else(|| {
                            boss_pos + Vec2::new(crate::core::rand::gen_range(-250.0, 250.0), crate::core::rand::gen_range(-250.0, 250.0))
                        });
                        let beam_rad = 60.0 * aoe_mult;
                        world.spatial_grid.query_nearby_into(target, beam_rad, &mut nearby_mobs);
                        for &idx in &nearby_mobs {
                            if radial_position(world.mobs.visible(), idx, target, beam_rad * beam_rad).is_some() {
                                world.damage_queue.push(DamagePacket::mob(
                                    Some(0),
                                    idx,
                                    world.mobs.visible().ids()[idx],
                                    effective_damage,
                                    DamageType::True,
                                    1.0,
                                ).with_owner(owner_boss_id));
                            }
                        }
                        let structures = &world.structures;
                        for (slot, pos) in structures.pos.iter().enumerate() {
                            if pos.distance_squared(target) < (structures.radius[slot] + beam_rad).powi(2) {
                                world.damage_queue.push(DamagePacket::structure(
                                    Some(0),
                                    structures.id[slot],
                                    effective_damage * 1.5,
                                    DamageType::True,
                                    1.0,
                                ).with_owner(owner_boss_id));
                            }
                        }
                        presentation.spawn_particles(target, 40, Tint::DarkPurple, beam_rad * 1.5);
                    }
                }

                // 1.52 Каскад Апокалипсиса (ЭВОЛЮЦИЯ): 5 сверхмассивных столпов погибели
                WeaponType::ApocalypseCascade => {
                    let count = 5 + weapon.bonus_projectiles as usize + extra_proj;
                    let base_target = cluster_target_pos.unwrap_or(boss_pos);
                    for i in 0..count {
                        let offset = Vec2::new((i as f32 - (count - 1) as f32 / 2.0) * 110.0, crate::core::rand::gen_range(-60.0, 60.0));
                        let strike_pt = base_target + offset;
                        let beam_rad = 85.0 * aoe_mult;
                        world.spatial_grid.query_nearby_into(strike_pt, beam_rad, &mut nearby_mobs);
                        for &idx in &nearby_mobs {
                            if radial_position(world.mobs.visible(), idx, strike_pt, beam_rad * beam_rad).is_some() {
                                world.damage_queue.push(DamagePacket::mob(
                                    Some(0),
                                    idx,
                                    world.mobs.visible().ids()[idx],
                                    effective_damage * 1.5,
                                    DamageType::True,
                                    1.0,
                                ).with_owner(owner_boss_id));
                            }
                        }
                        let structures = &world.structures;
                        for (slot, pos) in structures.pos.iter().enumerate() {
                            if pos.distance_squared(strike_pt) < (structures.radius[slot] + beam_rad).powi(2) {
                                world.damage_queue.push(DamagePacket::structure(
                                    Some(0),
                                    structures.id[slot],
                                    effective_damage * 2.0,
                                    DamageType::True,
                                    1.0,
                                ).with_owner(owner_boss_id));
                            }
                        }
                        presentation.spawn_particles(strike_pt, 50, Tint::Magenta, beam_rad * 1.8);
                    }
                }

                // Одна семья стазиса с разными радиусами и правилами расчёта урона.
                WeaponType::ChronoStasis | WeaponType::InfiniteDilation => {
                    let evolved = weapon.kind == WeaponType::InfiniteDilation;
                    let (radius, freeze, kind, penetration, particles, color) = if evolved {
                        (420.0, 4.0, DamageType::True, 1.0, 70, Tint::SkyBlue)
                    } else {
                        (240.0 * aoe_mult, 3.0, DamageType::Ice, armor_pen + 0.3, 30, Tint::Blue)
                    };
                    world.spatial_grid.query_nearby_into(boss_pos, radius, &mut nearby_mobs);
                    for &idx in &nearby_mobs {
                        if radial_position(world.mobs.visible(), idx, boss_pos, radius * radius).is_some()
                            && (!evolved || world.mobs.visible().health()[idx].is_alive())
                        {
                            let mob = world.mobs.row_mut(idx);
                            let damage = if evolved { (mob.health.current * 0.35).max(effective_damage) } else { effective_damage };
                            mob.status.apply_freeze(freeze);
                            world.damage_queue.push(DamagePacket::mob(
                                Some(0), idx, mob.id, damage, kind, penetration,
                            ).with_owner(owner_boss_id));
                        }
                    }
                    presentation.spawn_particles(boss_pos, particles, color, radius);
                }

                // 1.55 Астральный Саван: генерация защитных барьеров
                WeaponType::AstralCloak => {
                    if world.bosses.boss_inventory[actor].astral_cloak_charges < 3 {
                        world.bosses.boss_inventory[actor].astral_cloak_charges += 1;
                        presentation.push_audio(AudioEvent::AstralCloak);
                        presentation.spawn_particles(boss_pos, 25, Tint::Blank, 60.0);
                    }
                }

                // 1.56 Саван Кровавого Императора (ЭВОЛЮЦИЯ): до 4 барьеров и усиленная защита
                WeaponType::BloodEmperorShroud => {
                    if world.bosses.boss_inventory[actor].astral_cloak_charges < 4 {
                        world.bosses.boss_inventory[actor].astral_cloak_charges += 1;
                        presentation.push_audio(AudioEvent::BloodEmperorShroud);
                        presentation.spawn_particles(boss_pos, 35, Tint::Maroon, 80.0);
                    }
                }
            }
            if presentation.enabled() {
                match weapon.kind {
                    WeaponType::ArcaneScepter if tactical_target_pos.is_none() => {}
                    WeaponType::DeathRay | WeaponType::AstralCloak | WeaponType::BloodEmperorShroud
                    | WeaponType::BladeSquall | WeaponType::HolyHammer | WeaponType::LightBastion
                    | WeaponType::AegisOrbiters | WeaponType::InvincibleBastion
                    | WeaponType::SacredScriptures | WeaponType::InfernalLiturgy => {}
                    kind => presentation.push_audio(AudioEvent::weapon(kind)),
                }
            }
        }
    }

    world.bosses.boss_inventory[actor].weapons = weapons;

    // Пассивная регенерация здоровья от CrimsonHeartstone и др.
    let hp_regen = world.bosses.boss_inventory[actor].get_hp_regen();
    if hp_regen > 0.0 {
        world.bosses.boss_health[actor].heal(hp_regen * dt);
    }

    // Применение Луча Смерти по тактической цели
    if death_ray_fire {
        let target_dir = if let Some(target_pos) = tactical_target_pos {
            (target_pos - boss_pos).normalize_or_zero()
        } else {
            Vec2::new(1.0, 0.0)
        };

        let beam_len = 450.0;
        let beam_end = boss_pos + target_dir * beam_len;
        world.bosses.death_ray_active[actor] = Some((boss_pos, beam_end, crate::ecs::world::DEATH_RAY_LIFETIME));
        presentation.push_audio(AudioEvent::DeathRay);

        let in_beam = |pos: Vec2, padded_radius: f32| {
            let projection = (pos - boss_pos).dot(target_dir);
            if projection > 0.0 && projection < beam_len {
                let closest_pt = boss_pos + target_dir * projection;
                pos.distance_squared(closest_pt) < padded_radius.powi(2)
            } else {
                false
            }
        };
        let mobs = world.mobs.visible();
        let damage_queue = &mut world.damage_queue;
        let mut try_mob = |mob_idx: usize| {
            if let Some(&pos) = mobs.positions().get(mob_idx)
                && mobs.health()[mob_idx].is_alive()
                && in_beam(pos, mobs.radii()[mob_idx] + 28.0)
            {
                damage_queue.push(DamagePacket::mob(
                    Some(0),
                    mob_idx,
                    mobs.ids()[mob_idx],
                    death_ray_damage,
                    DamageType::True,
                    1.0,
                ).with_owner(owner_boss_id));
            }
        };
        if !world.spatial_grid.is_empty() && world.spatial_grid.len() == world.mobs.len() {
            world.spatial_grid.query_segment_thick(boss_pos, beam_end, 188.0, try_mob);
        } else {
            for mob_idx in 0..mobs.len() {
                try_mob(mob_idx);
            }
        }

        // Walls deliberately have no alive/faction filtering at this stage.
        let structures = &world.structures;
        for (slot, (&pos, &radius)) in structures.pos.iter().zip(structures.radius.iter()).enumerate() {
            if in_beam(pos, radius + 30.0) {
                damage_queue.push(DamagePacket::structure(
                    Some(0),
                    structures.id[slot],
                    death_ray_damage * 1.5,
                    DamageType::True,
                    1.0,
                ).with_owner(owner_boss_id));
            }
        }
    }

    // Модификаторы снарядов от пассивок и реликвий
    let has_colossal_eye = world.bosses.boss_inventory[actor].has_passive(crate::ecs::components::inventory::PassiveType::ColossalEye);
    let has_elder_mage_shard = world.bosses.boss_inventory[actor].has_passive(crate::ecs::components::inventory::PassiveType::ElderMageShard);
    let has_solar_relic = world.bosses.boss_inventory[actor].has_passive(crate::ecs::components::inventory::PassiveType::SolarRelic);

    // Аура Солнечного Венца (SolarRelic): наносит 40 святого урона/сек вокруг босса
    if has_solar_relic {
        let solar_rad = 180.0;
        world.spatial_grid.query_nearby_into(boss_pos, solar_rad, &mut nearby_mobs);
        for &idx in &nearby_mobs {
            if radial_position(world.mobs.visible(), idx, boss_pos, solar_rad * solar_rad).is_some() {
                world.damage_queue.push(DamagePacket::mob(
                    Some(0),
                    idx,
                    world.mobs.visible().ids()[idx],
                    40.0 * dt,
                    DamageType::Holy,
                    0.3,
                ).with_owner(owner_boss_id));
            }
        }
    }

    // Присваиваем ID и применяем эффекты реликвий и автонаведения
    let has_blessed_heart = world.bosses.boss_inventory[actor].has_passive(crate::ecs::components::inventory::PassiveType::BlessedHeart);

    for proj in &mut new_projectiles {
        proj.id = world.alloc_id();
        proj.prev_pos = proj.pos;
        if proj.faction == Faction::Boss {
            proj.owner_boss_id = owner_boss_id;
        }

        // 1. Врождённое самонаведение специфических типов оружия
        match proj.source_weapon {
            Some(WeaponType::MissileSwarm) => proj.homing_strength = 7.5,
            Some(WeaponType::DoomsdayBarrage) => proj.homing_strength = 9.5,
            Some(WeaponType::SoulPhantoms) => proj.homing_strength = 6.0,
            Some(WeaponType::BansheeWail) => proj.homing_strength = 8.0,
            Some(WeaponType::ArcaneScepter) => proj.homing_strength = 4.5,
            _ => {}
        }

        // 2. Реликвия "Благословенное Сердце": наделяет АБСОЛЮТНО ВСЕ снаряды босса мощным самонаведением!
        if has_blessed_heart && proj.faction == Faction::Boss {
            proj.homing_strength = proj.homing_strength.max(6.5);
        }

        if has_colossal_eye {
            proj.radius *= 1.5;
            proj.damage *= 2.0;
            proj.pierce += 99;
        }
        if has_elder_mage_shard {
            proj.pierce += 1;
        }
    }
    world.projectiles.append(&mut new_projectiles);
    world.acid_pools.append(&mut new_acid_pools);
    world.scratch.skills.projectiles = new_projectiles;
    world.scratch.skills.acid_pools = new_acid_pools;
    world.scratch.skills.nearby_mobs = nearby_mobs;
}

/// Updates ranged attacks once per world tick and aims each squad at its assigned Boss.
/// Altar-spawned units have no assigned player and choose the nearest living Boss.
pub fn update_enemy_mob_attacks(world: &mut World, dt: f32) {
    update_enemy_mob_attacks_with_presentation(&mut NoPresentation, world, dt)
}

pub fn update_enemy_mob_attacks_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, _dt: f32) {
    let bosses = &world.bosses;
    let mut fired = 0u32;
    let mut enemy_shots = std::mem::take(&mut world.scratch.skills.enemy_shots);

    let mobs = world.mobs.attack_columns();
    for (slot, &tier) in mobs.tiers.iter().enumerate() {
        let Some(range) = crate::content::mobs::cast_range(tier) else {
            continue;
        };
        if !mobs.health[slot].is_alive() {
            continue;
        }
        let timer = mobs.timers[slot];
        // A shot previously required timer <= 0. Reject an unordered timer too.
        if timer > 0.0 || timer.is_nan() {
            continue;
        }

        let pos = mobs.positions[slot];
        let assigned = mobs.targets[slot].and_then(|id| bosses.index_of(id))
            .filter(|&i| bosses.boss_health[i].is_alive());
        let Some(target_slot) = assigned.or_else(|| {
            bosses.iter().enumerate().filter(|(_, b)| b.boss_health.is_alive())
                .min_by(|(_, a), (_, b)| a.boss_pos.distance_squared(pos)
                    .total_cmp(&b.boss_pos.distance_squared(pos)))
                .map(|(i, _)| i)
        }) else { continue };

        if pos.distance_squared(bosses.boss_pos[target_slot]) < range * range {
            let (cooldown, damage, kind, speed, radius, weapon) = match tier {
                3 => (2.0, 18.0, DamageType::Physical, 230.0, 9.0, None),
                7 => (2.2, 35.0, DamageType::Fire, 260.0, 14.0, None),
                8 => (2.8, 70.0, DamageType::True, 280.0, 20.0, Some(WeaponType::ExecutionerAxe)),
                11 => (1.6, 48.0, DamageType::True, 260.0, 9.0, None),
                15 => (1.8, 110.0, DamageType::Fire, 300.0, 14.0, None),
                16 => (2.4, 160.0, DamageType::True, 320.0, 20.0, Some(WeaponType::ExecutionerAxe)),
                _ => continue,
            };
            mobs.timers[slot] = cooldown;
            fired |= 1u32 << tier;
            enemy_shots.push((pos, target_slot, damage, kind, speed, radius, weapon));
        }
    }

    if enemy_shots.is_empty() {
        world.scratch.skills.enemy_shots = enemy_shots;
        return;
    }
    // Outer Option: sampled this cast batch. Inner: actually constrained.
    let mut paths = [const { None }; crate::ecs::world::MAX_BOSSES];
    for (pos, target_slot, damage, damage_type, speed, radius, source_weapon) in enemy_shots.drain(..) {
        let id = world.alloc_id();
        let target = world.bosses.boss_pos[target_slot];
        let intent = world.bosses.boss_vel[target_slot];
        let path = paths[target_slot].get_or_insert_with(||
            super::arena::WalkPreview::sample(target, intent, &world.structures));
        let direction = match path {
            Some(path) => path.direction(pos, target, intent, speed),
            None => crate::core::math::calculate_lead_direction(pos, target, intent, speed)
                .unwrap_or_else(|| (target - pos).normalize_or_zero()),
        };
        world.projectiles.push(ProjectileEntity {
            id,
            pos,
            prev_pos: pos,
            vel: direction * speed,
            damage,
            damage_type,
            armor_penetration: 0.20,
            lifetime: super::arena::CAST_LIFETIME,
            radius,
            pierce: 1,
            faction: Faction::Director,
            owner_boss_id: None,
            homing_strength: 0.0,
            source_weapon,
        });
    }
    world.scratch.skills.enemy_shots = enemy_shots;
    if presentation.enabled() {
        use AudioEvent::*;
        for (tier, event) in [(3, Volley03), (7, Volley07), (8, Volley08), (11, Volley11),
                              (15, Volley15), (16, Volley16)] {
            if fired & (1 << tier) != 0 { presentation.push_audio(event); }
        }
    }
}

pub fn update_world_structures(world: &mut World, dt: f32) {
    update_world_structures_with_presentation(&mut NoPresentation, world, dt)
}

pub fn update_world_structures_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, dt: f32) {
    // Shared world timers run once per frame, while each player gets their own weapon timers.
    // 3. Импульсы, стены и спавн бойцов алтарей
    let mut altar_heal_pulses = std::mem::take(&mut world.scratch.skills.altar_heal_pulses);
    let mut altar_spawns = std::mem::take(&mut world.scratch.skills.altar_spawns);

    for slot in 0..world.structures.len() {
        let kind = world.structures.structure_type[slot];
        if crate::content::structures::is_altar_structure_type(kind) && world.structures.health[slot].is_alive() {
            let structure = world.structures.row_mut(slot);
            *structure.pulse_timer += dt;
            if *structure.pulse_timer >= 3.0 {
                *structure.pulse_timer = 0.0;
                altar_heal_pulses.push(*structure.pos);
            }

            *structure.spawn_timer += dt;
            let altar_tier = crate::content::structures::altar_tier_from_structure_type(kind).unwrap_or(1);
            if *structure.spawn_timer >= crate::content::structures::altar_spawn_interval(altar_tier) {
                *structure.spawn_timer = 0.0;
                altar_spawns.push((*structure.pos, altar_tier));
            }
        } else if kind == crate::content::structures::STRUCTURE_WALL && world.structures.health[slot].is_alive() {
            world.structures.lifetime[slot] -= dt;
            if world.structures.lifetime[slot] <= 0.0 {
                world.structures.health[slot].current = 0.0;
            }
        }
    }

    // 3.1 An active obelisk suppresses the activation cycle.
    let any_obelisk_active = world.structures.structure_type.iter().zip(world.structures.is_active.iter())
        .any(|(&kind, &active)| kind == crate::content::structures::STRUCTURE_OBELISK && active);
    let hero_alive = world.mobs.visible().any_live_hero();

    if !any_obelisk_active && !hero_alive {
        world.obelisk_cycle_timer -= dt;
        if world.obelisk_cycle_timer <= 0.0 {
            world.obelisk_cycle_timer = 60.0;
            let obelisk_indices: Vec<usize> = world.structures
                .iter()
                .enumerate()
                .filter(|(_, s)| s.structure_type == crate::content::structures::STRUCTURE_OBELISK && !s.is_active)
                .map(|(i, _)| i)
                .collect();

            if !obelisk_indices.is_empty() {
                let obelisk_hp = crate::content::structures::OBELISK_BASE_HP_PER_BOSS * world.living_boss_count().max(1) as f32;
                let choice = rand::gen_range(0, obelisk_indices.len());
                let target_idx = obelisk_indices[choice];
                if let Some(obelisk) = world.structures.get_mut(target_idx) {
                    *obelisk.is_active = true;
                    *obelisk.state_timer = crate::content::structures::OBELISK_CHARGE_SECONDS;
                    obelisk.health.max = obelisk_hp;
                    obelisk.health.current = obelisk_hp;
                    let pos = *obelisk.pos;

                    let half_w = crate::core::MAP_WIDTH * 0.5;
                    let half_h = crate::core::MAP_HEIGHT * 0.5;
                    let corner_name = if pos.x < half_w && pos.y < half_h {
                        "Северо-Запад"
                    } else if pos.x >= half_w && pos.y < half_h {
                        "Северо-Восток"
                    } else if pos.x < half_w && pos.y >= half_h {
                        "Юго-Запад"
                    } else {
                        "Юго-Восток"
                    };

                    presentation.shake_screen(22.0);
                    presentation.push_audio(AudioEvent::ObeliskActivate);

                    if presentation.enabled() {
                        // The countdown has a dedicated plate. Keep the one-shot
                        // announcement clear of both the plate and the core.
                        presentation.add_floating_text(
                            pos - glam::Vec2::Y * 228.,
                            format_args!("ИНФЕРНАЛЬНЫЙ РАЗЛОМ [{}]! 3 МИНУТЫ ДО ПРОРЫВА!", corner_name),
                            Tint::Gold,
                            1.05,
                        );

                        // Уведомление непосредственно над Боссом (и союзными боссами),
                        // чтобы игрок сразу узнал об активации даже вдали от обелиска!
                        let notify_positions: Vec<Vec2> = world.bosses.iter()
                            .filter(|p| p.boss_health.is_alive())
                            .map(|p| p.boss_pos)
                            .collect();
                        for player_pos in notify_positions {
                            presentation.add_floating_text(
                                player_pos,
                                format_args!("⚠️ ТРЕЩИТ ЗЕМЛЯ! АКТИВИРОВАН РАЗЛОМ: [{}]!", corner_name),
                                Tint::Gold,
                                4.5,
                            );
                        }
                    }

                    // Спавн элитных стражей Разлома вокруг активированного обелиска
                    let guard_tier = match world.boss_player_count() {
                        1 => 4, // Голем (Tier 4)
                        2 => 6, // Демон теней (Tier 6)
                        _ => 8, // Жнец Смерти (Tier 8)
                    };
                    let guard_count = (2 * world.boss_player_count()).clamp(2, 8);
                    for i in 0..guard_count {
                        let angle = (i as f32 / guard_count as f32) * std::f32::consts::TAU;
                        let guard_pos = pos + Vec2::new(angle.cos(), angle.sin()) * 115.0;
                        crate::content::mobs::spawn_elite_guard_at_pos(world, guard_tier, guard_pos);
                    }
                }
            }
        }
    }

    // 3.2 Таймер зарядки активного разлома и Прорыв
    let obelisk_reset_hp = crate::content::structures::OBELISK_BASE_HP_PER_BOSS * world.living_boss_count().max(1) as f32;
    let mut breach_event = None;
    for slot in 0..world.structures.len() {
        if world.structures.structure_type[slot] == crate::content::structures::STRUCTURE_OBELISK
            && world.structures.is_active[slot]
        {
            let st = world.structures.row_mut(slot);
            *st.state_timer -= dt;
            if *st.state_timer <= 0.0 {
                *st.is_active = false;
                st.health.max = obelisk_reset_hp;
                st.health.current = st.health.max;
                breach_event = Some((*st.id, *st.pos));
            }
        }
    }

    // ИНФЕРНАЛЬНЫЙ ПРОРЫВ: призыв элитного легиона по формуле (доход игрока * 15)
    if let Some((st_id, pos)) = breach_event {
        presentation.push_audio(AudioEvent::RiftBreach);
        world.structure_contributors.remove(&st_id);
        world.obelisk_contributors.remove(&st_id);
        presentation.shake_screen(22.0);
        presentation.spawn_particles(pos, 50, Tint::Purple, 240.0);
        presentation.spawn_particles(pos, 35, Tint::Red, 180.0);
        presentation.add_floating_text(pos - glam::Vec2::Y * 228., format_args!("ИНФЕРНАЛЬНЫЙ ПРОРЫВ! ОРДА ВЫРВАЛАСЬ!"), Tint::Red, 1.15);

        let income = if let Some(d) = world.directors.first() {
            d.income_rate + (world.structures.living_altar_slots().count() as f32 * 3.0)
        } else {
            12.0
        };
        let mut budget = income * 15.0 * world.boss_player_count() as f32;
        let current_spent = world.directors.first().map_or(0.0, |d| d.total_points_spent);

        while budget >= crate::content::mobs::get_squad_config(1).cost {
            // Spend the breach budget on the most expensive mob that is both
            // unlocked and affordable. This covers all 16 mob types and prevents
            // the previous hard-coded tier-8 ceiling from starving late-game waves.
            let candidate_tier = (1u8..=16).rev().find(|tier| {
                let config = crate::content::mobs::get_squad_config(*tier);
                current_spent >= config.unlock_spent_threshold && budget >= config.cost
            });
            let Some(candidate_tier) = candidate_tier else { break; };
            let cost = crate::content::mobs::get_squad_config(candidate_tier).cost;
            let offset = Vec2::new(rand::gen_range(-90.0, 90.0), rand::gen_range(-90.0, 90.0));
            crate::content::mobs::spawn_single_mob_at_pos(world, candidate_tier, pos + offset);
            budget -= cost;
        }
    }

    // Each altar's reinforcement wave scales with the number of Boss players.
    if !altar_spawns.is_empty() && world.boss_player_count() > 0 { presentation.push_audio(AudioEvent::AltarWave); }
    for (altar_pos, altar_tier) in altar_spawns.drain(..) {
        for _ in 0..world.boss_player_count() {
            let offset = Vec2::new(rand::gen_range(-25.0, 25.0), rand::gen_range(-25.0, 25.0));
            crate::content::mobs::spawn_single_mob_at_pos(world, altar_tier, altar_pos + offset);
        }
        if presentation.enabled() {
            presentation.spawn_particles(altar_pos, 5, Tint::AltarSpawn, 40.0);
        }
    }

    // Лечебный импульс (+35 HP союзным мобам каждые 3 секунды)
    if !altar_heal_pulses.is_empty() { presentation.push_audio(AudioEvent::AltarMend); }
    for altar_pos in altar_heal_pulses.drain(..) {
        world.spatial_grid.query_nearby_into(altar_pos, 180.0, &mut world.scratch.skills.nearby_mobs);
        for &idx in &world.scratch.skills.nearby_mobs {
            if radial_position(world.mobs.visible(), idx, altar_pos, 180.0 * 180.0).is_some() {
                let mob = world.mobs.row_mut(idx);
                mob.health.heal(35.0);
            }
        }
        presentation.spawn_particles(altar_pos, 20, Tint::Purple, 120.0);
    }
    world.scratch.skills.altar_spawns = altar_spawns;
    world.scratch.skills.altar_heal_pulses = altar_heal_pulses;
}

/// Обновление чёрных дыр: 1 сек красное предупреждение, затем 10 сек вращение вокруг хозяина (2 полных оборота),
/// притягивание, стан и периодический нефизический урон боссам.
pub fn update_black_holes(world: &mut World, dt: f32) {
    update_black_holes_with_presentation(&mut NoPresentation, world, dt)
}

pub fn update_black_holes_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, dt: f32) {
    if world.black_holes.is_empty() {
        return;
    }

    let mut hole_damage_events = std::mem::take(&mut world.scratch.skills.hole_damage_events);

    for bh in world.black_holes.iter_mut() {
        *bh.duration -= dt;
        *bh.spin_angle += 6.0 * dt;

        // Первую секунду (duration > 10.0) — предупреждение (is_active = false)
        if *bh.duration > 10.0 {
            *bh.is_active = false;
            continue;
        }
        if !*bh.is_active && *bh.duration > 0.0 { presentation.push_audio(AudioEvent::HoleLive); }
        *bh.is_active = true;

        // Вращение по орбите вокруг хозяина
        let mobs = world.mobs.visible();
        let owner_pos = mobs.ids().iter().enumerate()
            .find(|&(slot, &id)| id == *bh.owner_id && mobs.health()[slot].is_alive())
            .map_or(*bh.center_pos, |(slot, _)| mobs.positions()[slot]);

        *bh.orbit_angle += *bh.orbit_speed * dt;
        *bh.center_pos = owner_pos + Vec2::new(bh.orbit_angle.cos(), bh.orbit_angle.sin()) * *bh.orbit_dist;

        let pull_rad = *bh.radius * 2.5;
        hole_damage_events.push((*bh.center_pos, *bh.radius, pull_rad));
    }

    world.black_holes.retain_by(|holes, slot| holes.duration[slot] > 0.0);

    for (center, radius, pull_rad) in hole_damage_events.drain(..) {
        let pull_r2 = pull_rad * pull_rad;
        let rad_r2 = radius * radius;

        for mut player in world.bosses.iter_mut() {
            if player.boss_health.is_alive() {
                let d2 = player.boss_pos.distance_squared(center);
                if d2 < pull_r2 {
                    let dist = d2.sqrt().max(0.1);
                    let dir = (center - *player.boss_pos) / dist;
                    *player.boss_pos += dir * (140.0 * dt);
                    if d2 < rad_r2 {
                        let tangent = Vec2::new(-dir.y, dir.x);
                        *player.boss_pos += tangent * (90.0 * dt);
                        world.total_damage_dealt_to_boss +=
                            player.apply_damage(85.0 * dt, DamageType::True, DamageSourceKind::Hazard);
                    }
                }
            }
        }
    }
    world.scratch.skills.hole_damage_events = hole_damage_events;
}

/// Обновление Героев Директора (Tier 17 Пустота, Tier 18 Инферно) и их копий:
/// Таймер ярости (через 60с: +1% скорости и +1% размера в секунду), уникальные способности и спавн клонов.
pub fn update_heroes_and_clones(world: &mut World, dt: f32) {
    update_heroes_and_clones_with_presentation(&mut NoPresentation, world, dt)
}

pub fn update_heroes_and_clones_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, dt: f32) {
    // 1. Кулдаун призыва героев у Директоров
    for dir in world.directors.iter_mut() {
        if *dir.hero_cooldown > 0.0 {
            *dir.hero_cooldown = (*dir.hero_cooldown - dt).max(0.0);
        }
    }

    let mut live_bosses = [Vec2::ZERO; crate::ecs::world::MAX_BOSSES];
    let mut count = 0;
    for player in world.bosses.iter().filter(|player| player.boss_health.is_alive()) {
        live_bosses[count] = player.boss_pos;
        count += 1;
    }
    let find_nearest_boss = |from: Vec2| -> Vec2 {
        let mut best = from;
        let mut min_d2 = f32::MAX;
        for &bp in &live_bosses[..count] {
            let d2 = from.distance_squared(bp);
            if d2 < min_d2 {
                min_d2 = d2;
                best = bp;
            }
        }
        best
    };

    let mut scratch = std::mem::take(&mut world.scratch.skills.hero);
    let HeroScratch {
        hole_requests, clone_requests, proj_requests, cage_requests, absorb_gem_requests, hero_heals,
    } = &mut scratch;

    for i in 0..world.mobs.len() {
        if !world.mobs.has_hero_skills(i) || !world.mobs.visible().health()[i].is_alive() {
            continue;
        }
        let mob = world.mobs.row_mut(i);

        // 2. Логика Героев (is_hero)
        if mob.is_hero {
            // Обратный отсчёт до ярости (60с)
            if *mob.hero_enrage_timer > 0.0 && *mob.hero_enrage_timer <= dt { presentation.push_audio(AudioEvent::HeroRage); }
            *mob.hero_enrage_timer -= dt;
            if *mob.hero_enrage_timer <= 0.0 {
                // Режим ярости: +1% к скорости и +1% к размеру модельки и хитбокса каждую секунду
                *mob.speed *= 1.0 + 0.01 * dt;
                *mob.radius = (*mob.radius * (1.0 + 0.01 * dt)).min(160.0);
            }

            // Откат 4 способностей
            for timer in mob.hero_skill_timers.iter_mut() {
                if *timer > 0.0 {
                    *timer = (*timer - dt).max(0.0);
                }
            }

            let hero_pos = mob.pos;
            let hero_id = mob.id;
            let hero_tier = mob.tier;

            let target_pos = find_nearest_boss(hero_pos);
            let dist_to_target = hero_pos.distance(target_pos);

            if hero_tier == 17 {
                // --- ГЕРОЙ 1: ПУСТОТА ---
                // Скилл 0: Чёрная Дыра (КД 35с). Подходит к боссу на расстояние [дальность каста 280] - [диаметр 140] = 140 px
                if mob.hero_skill_timers[0] <= 0.0 && dist_to_target <= 320.0 {
                    mob.hero_skill_timers[0] = 35.0;
                    let orbit_dist = dist_to_target.clamp(120.0, 280.0);
                    let init_angle = (target_pos.y - hero_pos.y).atan2(target_pos.x - hero_pos.x);
                    hole_requests.push(BlackHoleSpawn {
                        owner_id: hero_id,
                        target_pos,
                        orbit_dist,
                        init_angle,
                    });
                }

                // Скилл 1: Копии Пустоты (КД 24с). Призывает 2 мелких стреляющих копии
                if mob.hero_skill_timers[1] <= 0.0 {
                    mob.hero_skill_timers[1] = 24.0;
                    presentation.push_audio(AudioEvent::Twins);
                    for k in 0..2 {
                        let offset = Vec2::new(
                            if k == 0 { -30.0 } else { 30.0 },
                            rand::gen_range(-20.0, 20.0),
                        );
                        clone_requests.push((hero_pos + offset, hero_id));
                    }
                }

                // Скилл 2: Гравитационный Коллапс (КД 20с). Поглощает кристаллы душ в 500px, получая щит/исцеление
                if mob.hero_skill_timers[2] <= 0.0 {
                    mob.hero_skill_timers[2] = 20.0;
                    absorb_gem_requests.push((i, hero_pos));
                }

                // Скилл 3: Астральная Сингулярность (КД 16с). 8 спиральных сфер Бездны, замедляющих боссов
                if mob.hero_skill_timers[3] <= 0.0 {
                    mob.hero_skill_timers[3] = 16.0;
                    presentation.push_audio(AudioEvent::Nova);
                    for k in 0..8 {
                        let angle = (k as f32) * (std::f32::consts::PI / 4.0);
                        let dir = Vec2::new(angle.cos(), angle.sin());
                        proj_requests.push(ProjSpawn {
                            pos: hero_pos,
                            vel: dir * 160.0,
                            damage: 28.0,
                            damage_type: DamageType::True,
                            armor_pen: 0.3,
                            pierce: 3,
                            radius: 12.0,
                            lifetime: 3.5,
                        });
                    }
                }
            } else if hero_tier == 18 {
                // --- ГЕРОЙ 2: АРХИДЕМОН ИНФЕРНО ---
                // Скилл 0: Извержение Магмы (КД 22с)
                if mob.hero_skill_timers[0] <= 0.0 {
                    mob.hero_skill_timers[0] = 22.0;
                    presentation.push_audio(AudioEvent::Magma);
                    for _ in 0..3 {
                        let offset = Vec2::new(rand::gen_range(-120.0, 120.0), rand::gen_range(-120.0, 120.0));
                        proj_requests.push(ProjSpawn {
                            pos: target_pos + offset,
                            vel: Vec2::ZERO,
                            damage: 65.0,
                            damage_type: DamageType::Fire,
                            armor_pen: 0.2,
                            pierce: 99,
                            radius: 36.0,
                            lifetime: 1.5,
                        });
                    }
                }

                // Скилл 1: Инфернальная Клетка (КД 30с). Запирает босса в кольцо костяных стен
                if mob.hero_skill_timers[1] <= 0.0 && dist_to_target <= 450.0 {
                    mob.hero_skill_timers[1] = 30.0;
                    cage_requests.push(target_pos);
                }

                // Скилл 2: Пылающий Панцирь (КД 18с). Пульсирует огнем в радиусе 160px
                if mob.hero_skill_timers[2] <= 0.0 {
                    mob.hero_skill_timers[2] = 18.0;
                    mob.status.burn_timer = 6.0;
                    presentation.push_audio(AudioEvent::BurningShell);
                }

                // Скилл 3: Метеор Апокалипсиса (КД 40с)
                if mob.hero_skill_timers[3] <= 0.0 {
                    mob.hero_skill_timers[3] = 40.0;
                    presentation.push_audio(AudioEvent::Meteor);
                    proj_requests.push(ProjSpawn {
                        pos: target_pos,
                        vel: Vec2::new(0.0, 60.0),
                        damage: 160.0,
                        damage_type: DamageType::Fire,
                        armor_pen: 0.4,
                        pierce: 99,
                        radius: 55.0,
                        lifetime: 2.2,
                    });
                }
            }
        }

        // 3. Логика мелких копий Пустоты (Void Clones)
        if !mob.is_hero && mob.tier == 17 && mob.owner_hero_id.is_some() {
            mob.hero_skill_timers[0] -= dt;
            if mob.hero_skill_timers[0] <= 0.0 {
                mob.hero_skill_timers[0] = 2.4;
                *mob.attack_count += 1;
                presentation.push_audio(AudioEvent::Echo);

                let target = find_nearest_boss(mob.pos);
                let dir = (target - mob.pos).normalize_or_zero();
                proj_requests.push(ProjSpawn {
                    pos: mob.pos,
                    vel: dir * crate::content::mobs::ECHO_SPEED,
                    damage: 18.0,
                    damage_type: DamageType::True,
                    armor_pen: 0.2,
                    pierce: 1,
                    radius: 7.0,
                    lifetime: crate::content::mobs::ECHO_LIFETIME,
                });

                // Каждая атака мелкой копии лечит хозяина-Пустоту!
                if let Some(owner_id) = mob.owner_hero_id {
                    hero_heals.push((owner_id, 18.0));
                }

                // Сделав 6 атак, они дублируются один раз и полностью исцеляются
                if *mob.attack_count >= 6 && !*mob.has_duplicated {
                    *mob.has_duplicated = true;
                    mob.health.current = mob.health.max;
                    clone_requests.push((mob.pos + Vec2::new(rand::gen_range(-18.0, 18.0), rand::gen_range(-18.0, 18.0)), mob.owner_hero_id.unwrap_or(0)));
                }
            }
        }
    }

    // Обработка поглощения душ
    for (mob_idx, hero_pos) in absorb_gem_requests.drain(..) {
        let mut absorbed = 0;
        world.gems.retain_by(|gems, slot| {
            if absorbed < 8 && gems.pos[slot].distance_squared(hero_pos) < 500.0 * 500.0 {
                absorbed += 1;
                false
            } else {
                true
            }
        });
        if absorbed > 0 {
            presentation.push_audio(AudioEvent::Absorb);
            if let Some(mob) = world.mobs.get_mut(mob_idx) {
                mob.health.heal(absorbed as f32 * 45.0);
            }
        }
    }

    // Создание Чёрных дыр
    if !hole_requests.is_empty() { presentation.push_audio(AudioEvent::HoleWarn); }
    for bh in hole_requests.drain(..) {
        let id = world.alloc_id();
        world.black_holes.push(crate::ecs::world::BlackHoleEntity {
            id,
            owner_id: bh.owner_id,
            center_pos: bh.target_pos,
            radius: 70.0,
            orbit_angle: bh.init_angle,
            orbit_dist: bh.orbit_dist,
            orbit_speed: 4.0 * std::f32::consts::PI / 10.0,
            duration: 11.0,
            is_active: false,
            spin_angle: 0.0,
        });
    }

    // Создание снарядов
    for p in proj_requests.drain(..) {
        let id = world.alloc_id();
        world.projectiles.push(ProjectileEntity {
            id,
            pos: p.pos,
            prev_pos: p.pos,
            vel: p.vel,
            damage: p.damage,
            damage_type: p.damage_type,
            armor_penetration: p.armor_pen,
            pierce: p.pierce,
            radius: p.radius,
            lifetime: p.lifetime,
            faction: Faction::Director,
            owner_boss_id: None,
            source_weapon: None,
            homing_strength: 0.0,
        });
    }

    // Создание клонов
    for (clone_pos, owner_id) in clone_requests.drain(..) {
        let id = world.alloc_id();
        let carapace_level = world.directors.first().map_or(0, |d| d.grade_carapace);
        let mut resistances = crate::ecs::components::combat::Resistances::default();
        crate::content::structures::apply_carapace(&mut resistances, carapace_level);
        world.mobs.push(crate::ecs::world::MobEntity {
            id,
            target_boss_id: None,
            pos: clone_pos,
            vel: Vec2::ZERO,
            speed: 65.0,
            health: crate::ecs::components::combat::Health::new(490.0),
            resistances,
            tier: 17,
            radius: 15.0,
            damage: 16.0,
            status: crate::ecs::components::combat::StatusEffects::default(),
            is_undead: false,
            is_elite: false,
            knockback_immune: false,
            knockback_vel: Vec2::ZERO,
            attack_timer: 0.0,
            is_hero: false,
            hero_enrage_timer: 999.0,
            hero_skill_timers: [0.0; 4],
            attack_count: 0,
            has_duplicated: true, // новые дубликаты уже не дублируются снова
            owner_hero_id: Some(owner_id),
            last_hit_boss_id: None,
        });
    }

    // Создание стен клетки Инферно
    if !cage_requests.is_empty() { presentation.push_audio(AudioEvent::Cage); }
    for cage_pos in cage_requests.drain(..) {
        for k in 0..6 {
            let angle = (k as f32) * (std::f32::consts::PI / 3.0);
            let wall_pos = cage_pos + Vec2::new(angle.cos(), angle.sin()) * 110.0;
            let id = world.alloc_id();
            let carapace_level = world.directors.first().map_or(0, |d| d.grade_carapace);
            let mut resistances = crate::ecs::components::combat::Resistances::default();
            crate::content::structures::apply_carapace(&mut resistances, carapace_level);
            world.structures.push(crate::ecs::world::StructureEntity {
                id,
                pos: wall_pos,
                health: crate::ecs::components::combat::Health::new(800.0),
                resistances,
                faction: Faction::Director,
                radius: 20.0,
                structure_type: crate::content::structures::STRUCTURE_WALL,
                pulse_timer: 0.0,
                spawn_timer: 0.0,
                lifetime: 6.0,
                max_lifetime: 6.0,
                is_active: true,
                state_timer: 0.0,
            });
        }
    }

    // Применение исцеления героям
    for (hero_id, amount) in hero_heals.drain(..) {
        if let Some(slot) = world.mobs.visible().ids().iter().position(|&id| id == hero_id) {
            let hero = world.mobs.row_mut(slot);
            if hero.health.is_alive() {
                hero.health.heal(amount);
            }
        }
    }
    world.scratch.skills.hero = scratch;
}


#[cfg(test)]
#[path = "skills/ranged_tests.rs"]
mod ranged_tests;

#[cfg(test)]
mod stasis_tests {
    use super::*;
    use crate::content::weapons::get_weapon_def;
    use crate::core::random::{Pcg32, with_game_rng};

    #[test]
    fn narrow_ability_columns_keep_grid_order_radius_and_rng() {
        use crate::ecs::components::combat::DamageTarget;
        use crate::ecs::world::MobEntity;

        let mut world = World::seeded(41, true);
        let origin = glam::vec2(1800.0, 1800.0);
        world.bosses.boss_pos[0] = origin;
        world.bosses.boss_inventory[0].weapons = vec![get_weapon_def(WeaponType::CathedralAura).initial_slot()];

        // Colliding cells include many corners outside the strict radial boundary.
        // Deliberately nonmonotonic stable IDs make a slot/ID sort visible.
        for i in 0..1024 {
            let dx = (i % 32) as f32 * 22.0 - 352.0;
            let dy = (i / 32) as f32 * 22.0 - 352.0;
            world.mobs.push(MobEntity::new_test(4000 - i, origin + glam::vec2(dx, dy), 1));
        }
        world.mobs.push(MobEntity::new_test(7400, origin + glam::vec2(340.0, 0.0), 1));
        world.mobs.push(MobEntity::new_test(7401, origin + glam::vec2(339.0, 0.0), 1));
        world.rebuild_spatial_grid();
        let mut nearby = Vec::new();
        world.spatial_grid.query_nearby_into(origin, 340.0, &mut nearby);
        let baseline_rows = nearby.iter().filter(|&&slot| world.mobs.get(slot).is_some()).count();
        let oracle: Vec<_> = nearby.iter().filter_map(|&slot| {
            let mob = world.mobs.get(slot)?;
            (mob.pos.distance_squared(origin) < 340.0 * 340.0).then_some((slot, mob.id))
        }).collect();

        let mut before = Pcg32::new(103);
        let (_, mut after) = with_game_rng(before, || update_skills(&mut world, 0, 0.05));
        assert_eq!(before.next_u32(), after.next_u32());
        let actual: Vec<_> = world.damage_queue.iter().filter_map(|p| match p.target {
            DamageTarget::Mob { index, id } => Some((index, id)),
            _ => None,
        }).collect();
        assert_eq!(actual, oracle);
        assert!(!actual.iter().any(|&(_, id)| id == 7400));
        assert!(actual.iter().any(|&(_, id)| id == 7401));
        assert!(baseline_rows > actual.len());
        // Candidate queue path constructs packets from these columns, with no MobMut per candidate.
        eprintln!("cathedral: baseline MobMut={baseline_rows}; column-only candidate MobMut=0; packets={}", actual.len());
    }

    #[test]
    fn narrow_hole_owner_survives_compaction_then_falls_back_when_dead_or_missing() {
        use crate::ecs::world::{BlackHoleEntity, MobEntity};

        let mut world = World::seeded(67, true);
        let victim = glam::vec2(1200.0, 1400.0);
        let owner = glam::vec2(1210.0, 1400.0);
        world.bosses.boss_pos[0] = victim;
        world.mobs.push(MobEntity::new_test(24, victim, 1));
        world.mobs.push(MobEntity::new_test(71, owner, 1));
        world.mobs.retain(|mob| mob.id != 24);
        assert_eq!(world.mobs.row(0).id, 71);
        world.black_holes.push(BlackHoleEntity {
            id: 900, owner_id: 71, center_pos: glam::vec2(600.0, 700.0), radius: 70.0,
            orbit_angle: 0.0, orbit_dist: 10.0, orbit_speed: 0.0, duration: 0.3,
            is_active: true, spin_angle: 0.0,
        });
        let rng = world.simulation_rng_preview();
        let dt = 0.125;
        update_black_holes(&mut world, dt);
        assert_eq!(world.black_holes.row(0).center_pos, owner + glam::vec2(10.0, 0.0));
        assert!(world.total_damage_dealt_to_boss > 0.0);

        world.mobs.row_mut(0).health.current = 0.0;
        world.mobs.positions_mut()[0] = glam::vec2(500.0, 500.0);
        update_black_holes(&mut world, dt);
        assert_eq!(world.black_holes.row(0).center_pos, owner + glam::vec2(20.0, 0.0));

        world.mobs.retain(|_| false);
        let dealt = world.total_damage_dealt_to_boss;
        update_black_holes(&mut world, dt);
        assert!(world.black_holes.is_empty());
        assert!(world.total_damage_dealt_to_boss > dealt, "expired hole still applies its final tick");
        assert_eq!(world.simulation_rng_preview(), rng);
    }


    #[test]
    fn death_ray_uses_the_same_order_and_strict_geometry_in_both_scan_modes() {
        use crate::ecs::components::combat::{DamageTarget, Health, Resistances};
        use crate::ecs::world::{MobEntity, StructureEntity};

        for indexed in [false, true] {
            let mut world = World::seeded(71, true);
            let origin = glam::vec2(1800.0, 1800.0);
            world.bosses.boss_pos[0] = origin;
            let owner = Some(world.bosses.id[0]);
            let mut ray = get_weapon_def(WeaponType::DeathRay).initial_slot();
            ray.damage = 25.0;
            world.bosses.boss_inventory[0].weapons = vec![ray];
            let expected_amount = 25.0 * world.bosses.boss_inventory[0].get_damage_multiplier();
            for (id, x, y, alive) in [
                (77, 260.0, 0.0, true), (23, 16.0, 0.0, true), (41, 0.0, 39.0, true),
                (33, 450.0, 0.0, true), (25, 350.0, 40.0, true),
                (91, 350.0, 39.0, true), (53, 375.0, 0.0, false),
            ] {
                let mut mob = MobEntity::new_test(id, origin + glam::vec2(x, y), 1);
                mob.radius = 12.0;
                if !alive { mob.health.current = 0.0; }
                world.mobs.push(mob);
            }
            for (id, x, y) in [(808, 235.0, 39.0), (704, 245.0, 40.0), (108, 450.0, 0.0)] {
                world.structures.push(StructureEntity {
                    id, pos: origin + glam::vec2(x, y), health: Health::new(0.0),
                    resistances: Resistances::default(), faction: Faction::Boss, radius: 10.0,
                    structure_type: 0, pulse_timer: 0.0, spawn_timer: 0.0,
                    lifetime: 5.0, max_lifetime: 5.0, is_active: true, state_timer: 0.0,
                });
            }
            if indexed { world.rebuild_spatial_grid(); }
            // Row oracle intentionally keeps the pre-refactor predicates and candidate traversal.
            let direction = Vec2::X;
            let beam_end = origin + direction * 450.0;
            let mut expected = Vec::new();
            let mut consider = |slot| {
                if let Some(mob) = world.mobs.get(slot) {
                    if mob.health.is_alive() {
                        let projection = (mob.pos - origin).dot(direction);
                        if projection > 0.0 && projection < 450.0 {
                            let closest = origin + direction * projection;
                            if mob.pos.distance_squared(closest) < (mob.radius + 28.0).powi(2) {
                                expected.push((DamageTarget::Mob { index: slot, id: mob.id }, expected_amount));
                            }
                        }
                    }
                }
            };
            if indexed {
                world.spatial_grid.query_segment_thick(origin, beam_end, 188.0, consider);
            } else {
                for slot in 0..world.mobs.len() { consider(slot); }
            }
            for st in world.structures.iter() {
                let projection = (st.pos - origin).dot(direction);
                if projection > 0.0 && projection < 450.0 {
                    let closest = origin + direction * projection;
                    if st.pos.distance_squared(closest) < (st.radius + 30.0).powi(2) {
                        expected.push((DamageTarget::Structure { id: st.id }, expected_amount * 1.5));
                    }
                }
            }
            assert_eq!(expected.len(), 4);
            let mut rng = Pcg32::new(110);
            let (_, mut after) = with_game_rng(rng, || update_skills(&mut world, 0, 0.05));
            assert_eq!(after.next_u32(), rng.next_u32());
            let (from, to, _) = world.bosses.death_ray_active[0].expect("ray was cast");
            assert_eq!((from, to), (origin, beam_end));
            let actual: Vec<_> = world.damage_queue.iter().map(|p| {
                assert_eq!(p.owner_boss_id, owner);
                assert_eq!(p.source_id, Some(0));
                assert_eq!(p.damage_type, DamageType::True);
                assert_eq!(p.armor_penetration, 1.0);
                (p.target, p.amount)
            }).collect();
            assert_eq!(actual, expected, "indexed={indexed}");
        }
    }


    #[test]
    fn life_drain_auras_preserve_fifo_and_packet_ranges_including_dead_candidates() {
        use crate::ecs::components::combat::DamageTarget;
        use crate::ecs::world::MobEntity;

        let mut world = World::seeded(99, true);
        let origin = glam::vec2(1800.0, 1800.0);
        world.bosses.boss_pos[0] = origin;
        let owner = world.bosses.id[0];
        let mut vampiric = get_weapon_def(WeaponType::VampiricAura).initial_slot();
        vampiric.level = 1;
        vampiric.damage = 25.0;
        let mut soul = get_weapon_def(WeaponType::SoulFeast).initial_slot();
        soul.damage = 50.0;
        world.bosses.boss_inventory[0].weapons = vec![vampiric, soul];
        let aoe = world.bosses.boss_inventory[0].get_aoe_multiplier();
        let dmg_multiplier = world.bosses.boss_inventory[0].get_damage_multiplier();
        for i in 0..1024 {
            let dx = (i % 32) as f32 * 16.0 - 256.0;
            let dy = (i / 32) as f32 * 16.0 - 256.0;
            world.mobs.push(MobEntity::new_test(4000 - i, origin + glam::vec2(dx, dy), 1));
        }
        world.mobs.push(MobEntity::new_test(7001, origin + glam::vec2(150.0 * aoe, 0.0), 1));
        world.mobs.push(MobEntity::new_test(7002, origin + glam::vec2(230.0 * aoe, 0.0), 1));
        let mut dead = MobEntity::new_test(7003, origin + glam::vec2(16.0, 0.0), 1);
        dead.health.current = 0.0;
        world.mobs.push(dead);
        world.rebuild_spatial_grid();

        let sentinel = DamagePacket::boss(Some(99), 11.0, DamageType::Physical, 0.0);
        world.damage_queue.push(sentinel.clone());
        let mut expected = vec![sentinel];
        let mut expected_drains = Vec::new();
        let mut old_full_rows = 0;
        for (radius, amount, ratio, cap) in [
            (150.0 * aoe, 25.0 * dmg_multiplier, 0.12, 45.0),
            (230.0 * aoe, (50.0 * dmg_multiplier) * 1.4, 0.25 / 1.4, 95.0),
        ] {
            let start = expected.len();
            let mut candidates = Vec::new();
            world.spatial_grid.query_nearby_into(origin, radius, &mut candidates);
            for i in candidates {
                if let Some(row) = world.mobs.get(i) {
                    old_full_rows += 1;
                    if row.pos.distance_squared(origin) < radius * radius {
                        expected.push(DamagePacket::mob(
                            Some(0), i, row.id, amount, DamageType::True, 1.0,
                        ).with_owner(Some(owner)));
                    }
                }
            }
            expected_drains.push((start..expected.len(), owner, ratio, cap, 0.0));
        }

        let mut prior = Pcg32::new(101);
        let (_, mut after) = with_game_rng(prior, || update_skills(&mut world, 0, 0.05));
        assert_eq!(after.next_u32(), prior.next_u32());
        assert_eq!(world.damage_queue.len(), expected.len());
        for (actual, old) in world.damage_queue.iter().zip(&expected) {
            assert_eq!((actual.source_id, actual.owner_boss_id, actual.target, actual.damage_type),
                       (old.source_id, old.owner_boss_id, old.target, old.damage_type));
            assert_eq!((actual.amount.to_bits(), actual.armor_penetration.to_bits()),
                       (old.amount.to_bits(), old.armor_penetration.to_bits()));
        }
        let drains: Vec<_> = world.scratch.damage_drains.iter()
            .map(|d| (d.packets.clone(), d.owner, d.ratio, d.cap, d.healing)).collect();
        assert_eq!(drains, expected_drains);
        for (cast, rejected_edge) in [7001, 7002].into_iter().enumerate() {
            let ids: Vec<_> = world.damage_queue[drains[cast].0.clone()].iter().filter_map(|packet| {
                match packet.target { DamageTarget::Mob { id, .. } => Some(id), _ => None }
            }).collect();
            assert!(ids.contains(&7003));
            assert!(!ids.contains(&rejected_edge));
        }
        assert!(old_full_rows > expected.len() - 1);
        eprintln!("life-drain: old full-row loads={old_full_rows}; accepted hits={}", expected.len() - 1);
    }


    #[test]
    fn narrow_s_tick_hero_absorb_preserves_stable_first_eight_and_request_order() {
        use crate::ecs::world::{MobEntity, SoulGemEntity};
        let mut world = World::seeded(29, true);
        let hero_positions = [glam::vec2(1400.0, 1800.0), glam::vec2(1700.0, 1800.0)];
        for (id, pos) in [95, 31].into_iter().zip(hero_positions) {
            let mut hero = MobEntity::new_test(id, pos, 17);
            hero.is_hero = true;
            hero.hero_enrage_timer = 50.0;
            hero.hero_skill_timers = [50.0, 50.0, 0.0, 50.0];
            hero.health.max = 1000.0;
            hero.health.current = 100.0;
            world.mobs.push(hero);
        }
        // First overlap gives the preceding hero priority. IDs are deliberately descending.
        for (i, x) in [900., 2200., 1500., 1490., 1480., 1470., 1460., 1450., 1440.,
                       1430., 1420., 1410., 2100., 2050., 2000., 1950., 1890., 1880., 1870.]
            .into_iter().enumerate() {
            world.gems.push(SoulGemEntity {
                id: 900 - i, pos: glam::vec2(x, 1800.0), xp_value: 13.0 + i as f32,
                is_magnet: i % 3 == 0,
            });
        }
        let mut old = world.gems.clone();
        let mut full_row_work = 0;
        let mut heals = [0.0; 2];
        for (request, center) in hero_positions.into_iter().enumerate() {
            let mut absorbed = 0;
            old.retain(|row| {
                full_row_work += 1;
                if row.pos.distance_squared(center) < 500.0 * 500.0 && absorbed < 8 {
                    absorbed += 1;
                    false
                } else {
                    true
                }
            });
            heals[request] = 100.0 + absorbed as f32 * 45.0;
        }
        assert_eq!(heals, [460.0, 460.0]);
        assert_eq!(&old.id[..2], &[900, 899]);
        assert_eq!(full_row_work, 30);
        let mut prior = Pcg32::new(202);
        let (_, mut after) = with_game_rng(prior, || update_heroes_and_clones(&mut world, 0.125));
        assert_eq!(after.next_u32(), prior.next_u32());
        let fields = |gems: &crate::ecs::gems::GemTable| gems.iter()
            .map(|g| (g.id, g.pos, g.xp_value.to_bits(), g.is_magnet)).collect::<Vec<_>>();
        assert_eq!(fields(&world.gems), fields(&old));
        for (slot, hp) in heals.into_iter().enumerate() {
            assert_eq!(world.mobs.row(slot).health.current, hp);
            assert_eq!(world.mobs.row(slot).hero_skill_timers[2], 20.0);
        }
        eprintln!("hero absorb: old materialized rows={full_row_work}; expected first-eight sets remove 16");
    }

    #[test]
    fn narrow_s_tick_structure_timers_only_touch_selected_live_or_active_types() {
        use crate::content::structures::{STRUCTURE_ALTAR, STRUCTURE_OBELISK, STRUCTURE_WALL};
        use crate::ecs::components::combat::{Health, Resistances};
        use crate::ecs::world::StructureEntity;
        let mut world = World::seeded(82, true);
        world.structures.clear();
        world.obelisk_cycle_timer = 60.0;
        for (slot, (kind, life, active)) in [
            (STRUCTURE_WALL, 100.0, false), (STRUCTURE_WALL, 0.0, false),
            (STRUCTURE_ALTAR, 100.0, true), (STRUCTURE_ALTAR, 0.0, true),
            (STRUCTURE_OBELISK, 100.0, false), (STRUCTURE_OBELISK, 0.0, true),
        ].into_iter().enumerate() {
            world.structures.push(StructureEntity {
                id: slot + 900, pos: glam::vec2(500.0 * slot as f32, 1400.0),
                health: Health::new(life), resistances: Resistances::default(),
                faction: Faction::Director, radius: 20.0, structure_type: kind,
                pulse_timer: 1.0, spawn_timer: 0.0, lifetime: 0.0625, max_lifetime: 1.0,
                is_active: active, state_timer: 1.0,
            });
        }
        let mut prior = Pcg32::new(106);
        let (_, mut after) = with_game_rng(prior, || update_world_structures(&mut world, 0.125));
        assert_eq!(after.next_u32(), prior.next_u32());
        let values: Vec<_> = world.structures.iter().map(|s|
            (s.id, s.health.current, s.lifetime, s.pulse_timer, s.spawn_timer, s.state_timer)
        ).collect();
        assert_eq!(values, [
            (900, 0.0, -0.0625, 1.0, 0.0, 1.0),
            (901, 0.0, 0.0625, 1.0, 0.0, 1.0),
            (902, 100.0, 0.0625, 1.125, 0.125, 1.0),
            (903, 0.0, 0.0625, 1.0, 0.0, 1.0),
            (904, 100.0, 0.0625, 1.0, 0.0, 1.0),
            (905, 0.0, 0.0625, 1.0, 0.0, 0.875),
        ]);
        // Active obelisks suppress cycle ticking even with zero HP.
        assert_eq!(world.obelisk_cycle_timer, 60.0);
    }

    #[test]
    fn stasis_variants_use_distinct_radii_and_damage_without_consuming_rng() {
        for (weapon, radius, time, damage, kind) in [
            (WeaponType::ChronoStasis, 240.0, 3.0, 25.0, DamageType::Ice),
            (WeaponType::InfiniteDilation, 420.0, 4.0, 35.0, DamageType::True),
        ] {
            let mut world = World::seeded(23, true);
            let origin = world.bosses.boss_pos[0];
            world.bosses.boss_inventory[0].weapons = vec![get_weapon_def(weapon).initial_slot()];
            world.bosses.boss_inventory[0].weapons[0].damage = 25.0;
            world.mobs.push(crate::ecs::world::MobEntity::new_test(40, origin + glam::vec2(radius - 1.0, 0.0), 1));
            world.mobs.push(crate::ecs::world::MobEntity::new_test(41, origin + glam::vec2(radius, 0.0), 1));
            world.rebuild_spatial_grid();
            let mut rng = Pcg32::new(27);
            let (_, mut after) = with_game_rng(rng, || update_skills(&mut world, 0, 0.05));
            assert_eq!(after.next_u32(), rng.next_u32());
            assert_eq!(world.damage_queue.len(), 1);
            assert_eq!(world.damage_queue[0].amount, damage);
            assert_eq!(world.damage_queue[0].damage_type, kind);
            assert_eq!(world.mobs.row(0).status.freeze_timer, time);
            assert_eq!(world.mobs.row(1).status.freeze_timer, 0.0);
        }
    }
}
