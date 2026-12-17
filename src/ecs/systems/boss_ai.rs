use glam::Vec2;
use crate::presentation::*;
use crate::core::rand;
use crate::core::math::{calculate_attract_force, calculate_repel_force};
use crate::ai::models::BossModel;
use crate::ai::neural_net::{
    BOSS_DASH_BASE_COOLDOWN_SECONDS, OUT_DASH, OUT_DASH_X, OUT_DASH_Y,
    OUT_MOVE_MAG, OUT_MOVE_X, OUT_MOVE_Y, OUT_REST,
};
use crate::ecs::components::inventory::{
    BossInventory, PassiveType, PerkChoice, WeaponType, MAX_PASSIVE_LEVEL, MAX_PASSIVE_SLOTS,
    MAX_WEAPON_LEVEL, MAX_WEAPON_SLOTS,
};
use crate::ecs::world::World;

#[derive(Default)]
pub(crate) struct BossMotion {
    pub distance_walked: f32,
    pub dashed: bool,
}

pub(crate) fn update_boss_ai(world: &mut World, actor: usize, dt: f32) -> BossMotion {
    update_boss_ai_with_presentation(&mut NoPresentation, world, actor, dt)
}

pub(crate) fn update_boss_ai_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, actor: usize, dt: f32) -> BossMotion {
    update_boss_timers(world, actor, dt);
    if !world.bosses.boss_health[actor].is_alive() {
        world.bosses.boss_vel[actor] = Vec2::ZERO;
        return BossMotion::default();
    }

    let boss_pos = world.bosses.boss_pos[actor];
    let map_w = crate::core::MAP_WIDTH;
    let map_h = crate::core::MAP_HEIGHT;

    let (desired_vel, should_dash, dash_dir) = if let Some(ref model) = world.boss_model {
        if let Some(ref net) = model.neural_net {
            world.bosses.boss_policy_think_ticks[actor] += 1;
            if !world.bosses.boss_policy_has_cached_action[actor]
                || world.bosses.boss_policy_think_ticks[actor] >= world.match_rules.boss_decision().ticks()
            {
                world.bosses.boss_policy_think_ticks[actor] = 0;
                let obs = crate::ai::sensors::extract_boss_observations(world, actor);
                let nn_out = net.forward(&obs);
                let move_intent = Vec2::new(nn_out[OUT_MOVE_X], nn_out[OUT_MOVE_Y]);
                let rest = nn_out[OUT_REST] > 0.5;
                let move_mag = if rest { 0.0 } else { nn_out[OUT_MOVE_MAG].clamp(0.0, 1.0) };
                let move_dir = if move_intent.length_squared() > 0.0025 {
                    move_intent.normalize()
                } else {
                    Vec2::ZERO
                };
                let max_speed = world.bosses.boss_inventory[actor].get_movement_speed(160.0);

                let velocity = if !rest {
                    move_dir * max_speed * move_mag
                } else {
                    Vec2::ZERO
                };
                let dash_raw = Vec2::new(nn_out[OUT_DASH_X], nn_out[OUT_DASH_Y]);
                world.bosses.boss_policy_move_dir[actor] = move_dir;
                world.bosses.boss_policy_move_mag[actor] = move_mag;
                world.bosses.boss_policy_dash[actor] = nn_out[OUT_DASH] > 0.5;
                world.bosses.boss_policy_dash_dir[actor] = if dash_raw.length_squared() > 0.04 {
                    dash_raw.normalize()
                } else if velocity.length_squared() > 1.0 {
                    move_dir
                } else {
                    Vec2::X
                };
                world.bosses.boss_policy_rest[actor] = rest;
                world.bosses.boss_policy_has_cached_action[actor] = true;
            }

            let max_speed = world.bosses.boss_inventory[actor].get_movement_speed(160.0);
            let desired_velocity = if world.bosses.boss_policy_rest[actor] {
                Vec2::ZERO
            } else {
                world.bosses.boss_policy_move_dir[actor] * max_speed * world.bosses.boss_policy_move_mag[actor]
            };
            (
                desired_velocity,
                world.bosses.boss_policy_dash[actor] && world.bosses.boss_dash_cooldown[actor] <= 0.0,
                world.bosses.boss_policy_dash_dir[actor],
            )
        } else {
            compute_heuristic_movement(world, actor, boss_pos, map_w, map_h, Some(model))
        }
    } else {
        compute_heuristic_movement(world, actor, boss_pos, map_w, map_h, None)
    };

    if should_dash {
        resolve_boss_dash_with_presentation(presentation, world, actor, dash_dir);
    } else {
        world.bosses.boss_vel[actor] = desired_vel;
        let boss = world.bosses.row_mut(actor);
        *boss.boss_pos += *boss.boss_vel * dt;
        if world.bosses.boss_vel[actor].length_squared() > 1.0 {
            world.bosses.boss_facing[actor] = world.bosses.boss_vel[actor].normalize();
        }
    }

    clamp_boss_to_arena(world, actor);
    BossMotion {
        distance_walked: if should_dash { 0.0 } else { boss_pos.distance(world.bosses.boss_pos[actor]) },
        dashed: should_dash,
    }
}

pub(crate) fn update_player_boss(
    world: &mut World,
    actor: usize,
    dt: f32,
    move_dir: Vec2,
    aim_dir: Vec2,
    dash_pressed: bool,
) -> BossMotion {
    update_player_boss_with_presentation(&mut NoPresentation, world, actor, dt, move_dir, aim_dir, dash_pressed)
}

pub(crate) fn update_player_boss_with_presentation(
    presentation: &mut dyn PresentationSink,
    world: &mut World,
    actor: usize,
    dt: f32,
    move_dir: Vec2,
    aim_dir: Vec2,
    dash_pressed: bool,
) -> BossMotion {
    update_boss_timers(world, actor, dt);
    if !world.bosses.boss_health[actor].is_alive() {
        world.bosses.boss_vel[actor] = Vec2::ZERO;
        return BossMotion::default();
    }
    let start = world.bosses.boss_pos[actor];
    if move_dir.length_squared() > 0.01 {
        world.bosses.boss_facing[actor] = move_dir.normalize();
    }
    let dashed = dash_pressed && world.bosses.boss_dash_cooldown[actor] <= 0.0;
    if dashed {
        let direction = if move_dir.length_squared() > 0.01 {
            move_dir.normalize()
        } else if aim_dir.length_squared() > 0.01 {
            aim_dir.normalize()
        } else {
            world.bosses.boss_facing[actor]
        };
        resolve_boss_dash_with_presentation(presentation, world, actor, direction);
    } else {
        let speed = world.bosses.boss_inventory[actor].get_movement_speed(160.0);
        world.bosses.boss_vel[actor] = if move_dir.length_squared() > 0.01 {
            move_dir.normalize() * speed
        } else {
            Vec2::ZERO
        };
        let boss = world.bosses.row_mut(actor);
        *boss.boss_pos += *boss.boss_vel * dt;
    }
    clamp_boss_to_arena(world, actor);
    BossMotion {
        distance_walked: if dashed { 0.0 } else { start.distance(world.bosses.boss_pos[actor]) },
        dashed,
    }
}

fn update_boss_timers(world: &mut World, actor: usize, dt: f32) {
    if world.bosses.boss_dash_cooldown[actor] > 0.0 {
        world.bosses.boss_dash_cooldown[actor] = (world.bosses.boss_dash_cooldown[actor] - dt).max(0.0);
    }
    if world.bosses.boss_invulnerable_timer[actor] > 0.0 {
        world.bosses.boss_invulnerable_timer[actor] = (world.bosses.boss_invulnerable_timer[actor] - dt).max(0.0);
    }
    if world.bosses.boss_inventory[actor].perk_announcement_timer > 0.0 {
        world.bosses.boss_inventory[actor].perk_announcement_timer = (world.bosses.boss_inventory[actor].perk_announcement_timer - dt).max(0.0);
    }

    // Затухание недавнего урона и обновление внутренней телеметрии
    world.bosses.boss_inventory[actor].update_damage_decay(dt);
}

pub fn resolve_boss_dash(world: &mut World, actor: usize, dash_dir: Vec2) {
    resolve_boss_dash_with_presentation(&mut NoPresentation, world, actor, dash_dir)
}

pub fn resolve_boss_dash_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, actor: usize, dash_dir: Vec2) {
    let map_w = crate::core::MAP_WIDTH;
    let map_h = crate::core::MAP_HEIGHT;
    let dir = if dash_dir.length_squared() > 0.01 { dash_dir.normalize() } else { world.bosses.boss_facing[actor] };
    let old_pos = world.bosses.boss_pos[actor];
    let dash_target = (old_pos + dir * 180.0)
        .clamp(Vec2::new(60.0, 60.0), Vec2::new(map_w - 60.0, map_h - 60.0));
    world.bosses.boss_pos[actor] = dash_target;
    world.bosses.boss_vel[actor] = Vec2::ZERO;
    world.bosses.boss_facing[actor] = dir;
    world.bosses.boss_invulnerable_timer[actor] = 0.25;
    world.bosses.boss_dash_cooldown[actor] = BOSS_DASH_BASE_COOLDOWN_SECONDS
        * world.bosses.boss_inventory[actor].get_cooldown_multiplier();

    presentation.cue(Cue::Dash { from: old_pos, to: dash_target });

    let shots = &mut world.projectiles;
    for (slot, &faction) in shots.faction.iter().enumerate() {
        if faction == crate::ecs::components::combat::Faction::Director
            && shots.pos[slot].distance_squared(dash_target) < 130.0 * 130.0
        {
            shots.lifetime[slot] = 0.0;
            shots.pierce[slot] = 0;
        }
    }
    let owner = world.bosses.id[actor];
    let pad = Vec2::splat(90.0);
    world.spatial_grid.query_aabb_unique(dash_target - pad, dash_target + pad, |idx| {
        let visible = world.mobs.visible();
        if let Some(&pos) = visible.positions().get(idx)
            && visible.health()[idx].is_alive()
            && pos.distance_squared(dash_target) < 90.0 * 90.0
        {
            let mob = world.mobs.row_mut(idx);
            mob.health.take_attributed_damage(80.0, mob.last_hit_boss_id, Some(owner));
            if !mob.knockback_immune {
                *mob.knockback_vel += dir * 240.0;
            }
        }
    });
    let mut structure_contribution_ids = Vec::new();
    let structures = &mut world.structures;
    for (slot, &kind) in structures.structure_type.iter().enumerate() {
        if structures.health[slot].is_alive()
            && crate::content::structures::boss_can_damage_kind(kind, structures.is_active[slot])
            && structures.pos[slot].distance_squared(dash_target) < 65.0 * 65.0
        {
            let applied = structures.health[slot].take_damage(160.0);
            if applied > 0.0
                && (crate::content::structures::is_altar_structure_type(kind)
                    || kind == crate::content::structures::STRUCTURE_OBELISK)
            {
                structure_contribution_ids.push(structures.id[slot]);
            }
        }
    }
    for id in structure_contribution_ids { world.record_structure_contribution_for(owner, id); }
}

fn clamp_boss_to_arena(world: &mut World, actor: usize) {
    world.bosses.boss_pos[actor] = super::arena::inside_arena(world.bosses.boss_pos[actor]);
}

/// Вспомогательный расчет эвристического движения (только для моделей без обученной нейросети)
fn compute_heuristic_movement(
    world: &World,
    actor: usize,
    boss_pos: Vec2,
    map_w: f32,
    map_h: f32,
    model: Option<&BossModel>,
) -> (Vec2, bool, Vec2) {
    let (repulsion, attraction, dash_danger, retreat_hp) = model.map_or(
        (BossModel::DEFAULT_MOB_REPULSION, BossModel::DEFAULT_GEM_ATTRACTION,
            BossModel::DEFAULT_DASH_DANGER, BossModel::DEFAULT_RETREAT_HP),
        |model| (model.mob_repulsion_weight, model.gem_attraction_weight,
            model.dash_danger_threshold, model.retreat_hp_threshold),
    );
    let hp_ratio = world.bosses.boss_health[actor].current / world.bosses.boss_health[actor].max;
    let is_critical_hp = hp_ratio < retreat_hp;

    // 1. Отталкивание от мобов
    let mut total_force = Vec2::ZERO;
    let mut mobs_in_close = 0;
    let pad = Vec2::splat(180.0);
    let positions = world.mobs.visible().positions();
    world.spatial_grid.query_aabb_unique(boss_pos - pad, boss_pos + pad, |idx| {
        if let Some(&pos) = positions.get(idx) {
            mobs_in_close += usize::from(pos.distance_squared(boss_pos) < 90.0 * 90.0);
            total_force += calculate_repel_force(boss_pos, pos, 180.0, repulsion);
        }
    });

    // 2. Притяжение к кристаллам
    let mut closest_magnet = None;
    let mut min_magnet_dist_sq = f32::MAX;
    for (slot, &is_magnet) in world.gems.is_magnet.iter().enumerate() {
        if is_magnet {
            let pos = world.gems.pos[slot];
            let dist_sq = pos.distance_squared(boss_pos);
            if dist_sq < min_magnet_dist_sq {
                min_magnet_dist_sq = dist_sq;
                closest_magnet = Some(pos);
            }
        }
    }
    if let Some(m_pos) = closest_magnet {
        let magnet_pull = calculate_attract_force(boss_pos, m_pos, map_w, attraction * 3.5);
        total_force += magnet_pull;
    } else {
        let mut closest_gem_dist_sq = 260.0 * 260.0;
        let mut gem_pull = Vec2::ZERO;
        for &pos in world.gems.pos.iter() {
            let dist_sq = pos.distance_squared(boss_pos);
            if dist_sq < closest_gem_dist_sq {
                closest_gem_dist_sq = dist_sq;
                gem_pull = calculate_attract_force(boss_pos, pos, 260.0, attraction);
            }
        }
        total_force += gem_pull;
    }

    // 3. Отталкивание от стен
    let wall_margin = 220.0;
    let wall_push = 650.0;
    if boss_pos.x < wall_margin {
        let factor = 1.0 - (boss_pos.x / wall_margin).clamp(0.0, 1.0);
        total_force.x += wall_push * factor * factor;
    } else if boss_pos.x > map_w - wall_margin {
        let factor = 1.0 - ((map_w - boss_pos.x) / wall_margin).clamp(0.0, 1.0);
        total_force.x -= wall_push * factor * factor;
    }
    if boss_pos.y < wall_margin {
        let factor = 1.0 - (boss_pos.y / wall_margin).clamp(0.0, 1.0);
        total_force.y += wall_push * factor * factor;
    } else if boss_pos.y > map_h - wall_margin {
        let factor = 1.0 - ((map_h - boss_pos.y) / wall_margin).clamp(0.0, 1.0);
        total_force.y -= wall_push * factor * factor;
    }

    let heavy_ranged_fire = world.bosses.boss_inventory[actor].ranged_damage_recent > 40.0;
    let should_dash = (mobs_in_close >= dash_danger || is_critical_hp || heavy_ranged_fire)
        && world.bosses.boss_dash_cooldown[actor] <= 0.0;
    let dash_dir = if total_force.length_squared() > 1.0 { total_force.normalize() } else { Vec2::X };

    let max_speed = world.bosses.boss_inventory[actor].get_movement_speed(160.0);
    let desired_vel = if total_force.length_squared() > 4.0 {
        total_force.normalize_or_zero() * max_speed
    } else {
        Vec2::ZERO
    };

    (desired_vel, should_dash, dash_dir)
}

fn get_weapon_index(kind: WeaponType) -> usize {
    match kind {
        WeaponType::WindBlade | WeaponType::BladeSquall => 0,
        WeaponType::FireAura | WeaponType::NetherBlaze => 1,
        WeaponType::ArcaneScepter | WeaponType::DeathRay => 2,
        WeaponType::HolyHammer | WeaponType::LightBastion => 3,
        WeaponType::IceShards | WeaponType::BlizzardStorm => 4,
        WeaponType::PoisonOrbs | WeaponType::ToxicPestilence => 5,
        WeaponType::ExecutionerAxe | WeaponType::WhirlwindCleaver => 6,
        WeaponType::CelestialBow | WeaponType::StarfallBarrage => 7,
        WeaponType::ThunderOrb | WeaponType::ThunderstormWrath => 8,
        WeaponType::BloodDaggers | WeaponType::BloodHarvest => 9,
        WeaponType::SingularityOrb | WeaponType::EventHorizon => 10,
        WeaponType::ChainFrost | WeaponType::AbsoluteZero => 11,
        WeaponType::BrimstoneRay | WeaponType::InfernalCataclysm => 12,
        WeaponType::MissileSwarm | WeaponType::DoomsdayBarrage => 13,
        WeaponType::ChainLightning | WeaponType::StormGodWrath => 14,
        WeaponType::AegisOrbiters | WeaponType::InvincibleBastion => 15,
        WeaponType::FallingLuminary | WeaponType::ArmageddonStorm => 16,
        WeaponType::VoidRift | WeaponType::SingularityCollapse => 17,
        WeaponType::SoulPhantoms | WeaponType::BansheeWail => 18,
        WeaponType::DivineBell | WeaponType::CathedralAura => 19,
        WeaponType::SacredScriptures | WeaponType::InfernalLiturgy => 20,
        WeaponType::FaithBoomerang | WeaponType::HeavenlyJudgment => 21,
        WeaponType::CursedChalice | WeaponType::BloodDeluge => 22,
        WeaponType::VampiricAura | WeaponType::SoulFeast => 23,
        WeaponType::RunicPrism | WeaponType::SpatialShatter => 24,
        WeaponType::AbyssalBeam | WeaponType::ApocalypseCascade => 25,
        WeaponType::ChronoStasis | WeaponType::InfiniteDilation => 26,
        WeaponType::AstralCloak | WeaponType::BloodEmperorShroud => 27,
    }
}

fn get_passive_index(kind: PassiveType) -> usize {
    crate::ai::sensors::passive_type_to_index(kind)
}

fn evaluate_perk_choice(
    choice: &PerkChoice,
    inventory: &BossInventory,
    model: Option<&crate::ai::models::BossModel>,
) -> f32 {
    let mut score = 50.0f32;

    let default_weights = crate::ai::models::default_combo_archetype_weights();
    let archetype_weights = model.map(|m| &m.combo_archetype_weights).unwrap_or(&default_weights);
    let synergy_seeking = model.map(|m| m.synergy_seeking_weight).unwrap_or(1.6);

    let mut archetype_counts = [0usize; 6];
    for w in &inventory.weapons {
        for &a in crate::ai::models::weapon_archetypes(w.kind) {
            archetype_counts[a] += 1;
        }
    }
    for p in &inventory.passives {
        for &a in crate::ai::models::passive_archetypes(p.kind) {
            archetype_counts[a] += 1;
        }
    }

    match choice {
        PerkChoice::EvolveWeapon { from: _, to } => {
            score += 380.0 * synergy_seeking;
            for &a in crate::ai::models::weapon_archetypes(*to) {
                let weight = archetype_weights.get(a).copied().unwrap_or(1.0);
                score += weight * 60.0;
            }
        }
        PerkChoice::UpgradeWeapon(kind) => {
            let w_idx = get_weapon_index(*kind);
            let genetic_priority = model
                .and_then(|m| m.weapon_priorities.get(w_idx).copied())
                .unwrap_or(1.0);
            score += genetic_priority * 45.0;

            if let Some(needed_passive) = BossInventory::get_evolution_passive_for_weapon(*kind) {
                if inventory.has_passive(needed_passive) {
                    score += 190.0 * synergy_seeking;
                }
            }

            for &a in crate::ai::models::weapon_archetypes(*kind) {
                let weight = archetype_weights.get(a).copied().unwrap_or(1.0);
                let count = archetype_counts[a];
                score += weight * (25.0 + count as f32 * 40.0) * synergy_seeking;
            }

            if let Some(w) = inventory.weapons.iter().find(|w| w.kind == *kind) {
                score += (w.level as f32) * 12.0;
            }
        }
        PerkChoice::UpgradePassive(kind) => {
            let p_idx = get_passive_index(*kind);
            let genetic_priority = model
                .and_then(|m| m.passive_priorities.get(p_idx).copied())
                .unwrap_or(1.0);
            score += genetic_priority * 45.0;

            for w in &inventory.weapons {
                if BossInventory::is_evolution_partner(w.kind, *kind) {
                    score += 210.0 * synergy_seeking;
                }
            }

            for &a in crate::ai::models::passive_archetypes(*kind) {
                let weight = archetype_weights.get(a).copied().unwrap_or(1.0);
                let count = archetype_counts[a];
                score += weight * (25.0 + count as f32 * 40.0) * synergy_seeking;
            }
        }
        PerkChoice::LimitBreakTitanVigor => {
            score += 85.0;
        }
        PerkChoice::LimitBreakAdaptiveArmor => {
            score += 85.0;
        }
        PerkChoice::LimitBreakPredatorSpeed => {
            score += 70.0;
        }
        PerkChoice::LimitBreakDamage { .. } | PerkChoice::LimitBreakCooldown { .. } | PerkChoice::LimitBreakProjectiles { .. } => {
            score += 75.0;
        }
    }

    score += rand::gen_range(0.0, 8.0);
    score
}

/// Адаптивный выбор из 3 карт при Level-Up босса на основе синергий и ДНК-приоритетов
pub fn handle_boss_level_up(world: &mut World, actor: usize) {
    handle_boss_level_up_with_presentation(&mut NoPresentation, world, actor)
}

pub fn handle_boss_level_up_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, actor: usize) {
    let choices = generate_perk_choices(&world.bosses.boss_inventory[actor]);
    if choices.is_empty() {
        return;
    }

    let model_clone = world.boss_model.clone();

    let mut best_choice = choices[0].clone();
    let mut best_score = -1000.0;

    for choice in &choices {
        let score = evaluate_perk_choice(
            choice,
            &world.bosses.boss_inventory[actor],
            model_clone.as_ref(),
        );

        if score > best_score {
            best_score = score;
            best_choice = choice.clone();
        }
    }

    // Применение выбранного перка
    apply_perk_choice_with_presentation(presentation, world, actor, best_choice);
}

pub fn generate_perk_choices(inventory: &BossInventory) -> Vec<PerkChoice> {
    let mut available: Vec<(PerkChoice, f32)> = Vec::new();

    // 1. Проверяем готовые эволюции (приоритетнейшие карты)
    for i in 0..inventory.weapons.len() {
        if let Some(evolved) = inventory.can_evolve(i) {
            let from = inventory.weapons[i].kind;
            available.push((PerkChoice::EvolveWeapon { from, to: evolved }, 500.0));
        }
    }

    // 2. Улучшение существующих оружий (приоритет возрастает к 8 уровню)
    for w in &inventory.weapons {
        if w.level < MAX_WEAPON_LEVEL && !w.is_evolved {
            let weight = if w.level >= 6 { 140.0 } else { 75.0 };
            available.push((PerkChoice::UpgradeWeapon(w.kind), weight));
        }
    }

    // 3. Добавление новых базовых оружий (14 видов)
    if inventory.weapons.len() < MAX_WEAPON_SLOTS {
        for recipe in &crate::content::weapons::EVOLUTION_RECIPES {
            let bw = recipe.base;
            if !inventory.has_weapon(bw) {
                let has_pair = inventory.has_passive(recipe.passive);
                let weight = if has_pair { 180.0 } else { 45.0 };
                available.push((PerkChoice::UpgradeWeapon(bw), weight));
            }
        }
    }

    // 4. Улучшение существующих пассивок
    for p in &inventory.passives {
        if p.level < MAX_PASSIVE_LEVEL {
            let weight = 70.0 + (p.level as f32 * 10.0);
            available.push((PerkChoice::UpgradePassive(p.kind), weight));
        }
    }

    // 5. Добавление новых пассивок (35 видов)
    if inventory.passives.len() < MAX_PASSIVE_SLOTS {
        let all_passives = crate::content::passives::ALL_PASSIVES;
        for ap in all_passives {
            // При обычном level-up босс не может получать новые реликвии (только из Обелисков)
            if crate::content::passives::is_legendary_relic(ap) {
                continue;
            }
            if !inventory.has_passive(ap) {
                let has_pair = match ap {
                    PassiveType::SpeedGloves => inventory.has_weapon(WeaponType::WindBlade),
                    PassiveType::GiantHeart => inventory.has_weapon(WeaponType::FireAura),
                    PassiveType::CooldownTome => inventory.has_weapon(WeaponType::ArcaneScepter) || inventory.has_weapon(WeaponType::AbyssalBeam),
                    PassiveType::LightArmor => inventory.has_weapon(WeaponType::HolyHammer),
                    PassiveType::FrostRing => inventory.has_weapon(WeaponType::IceShards),
                    PassiveType::CorrosiveFlask => inventory.has_weapon(WeaponType::PoisonOrbs),
                    PassiveType::CrimsonHeartstone => inventory.has_weapon(WeaponType::ExecutionerAxe) || inventory.has_weapon(WeaponType::VampiricAura),
                    PassiveType::EagleScope => inventory.has_weapon(WeaponType::CelestialBow),
                    PassiveType::ChronoHourglass => inventory.has_weapon(WeaponType::ThunderOrb) || inventory.has_weapon(WeaponType::SacredScriptures),
                    PassiveType::MagnetSphere => inventory.has_weapon(WeaponType::BloodDaggers),
                    PassiveType::TeslaCoil => inventory.has_weapon(WeaponType::SingularityOrb),
                    PassiveType::FortuneCoin => inventory.has_weapon(WeaponType::ChainFrost) || inventory.has_weapon(WeaponType::FaithBoomerang),
                    PassiveType::PrismaticFocus => inventory.has_weapon(WeaponType::BrimstoneRay) || inventory.has_weapon(WeaponType::CursedChalice),
                    PassiveType::TitanAegis => inventory.has_weapon(WeaponType::MissileSwarm) || inventory.has_weapon(WeaponType::AstralCloak),
                    PassiveType::RevivalPhylactery => inventory.has_weapon(WeaponType::AegisOrbiters),
                    PassiveType::ElderMageShard => inventory.has_weapon(WeaponType::ArcaneScepter) || inventory.has_weapon(WeaponType::ChainLightning),
                    PassiveType::DoomedBlade => inventory.has_weapon(WeaponType::WindBlade) || inventory.has_weapon(WeaponType::ExecutionerAxe),
                    PassiveType::OccultPrism => inventory.has_weapon(WeaponType::VoidRift),
                    PassiveType::SolarRelic => inventory.has_weapon(WeaponType::HolyHammer) || inventory.has_weapon(WeaponType::CelestialBow),
                    PassiveType::StaticCore => inventory.has_weapon(WeaponType::ChainLightning),
                    PassiveType::ColossalEye => inventory.has_weapon(WeaponType::IceShards) || inventory.has_weapon(WeaponType::MissileSwarm),
                    PassiveType::BlessedHeart => inventory.has_weapon(WeaponType::CelestialBow) || inventory.has_weapon(WeaponType::DivineBell),
                    PassiveType::Pyromaniac => inventory.has_weapon(WeaponType::FallingLuminary) || inventory.has_weapon(WeaponType::FireAura),
                    PassiveType::SoulHarvester => inventory.has_weapon(WeaponType::SoulPhantoms) || inventory.has_weapon(WeaponType::BloodDaggers),
                    PassiveType::DivinityAura => inventory.has_weapon(WeaponType::DivineBell),
                    PassiveType::UkuleleResonance => inventory.has_weapon(WeaponType::ChainLightning) || inventory.has_weapon(WeaponType::ThunderOrb),
                    PassiveType::FateWeaver => inventory.has_passive(PassiveType::FortuneCoin),
                    PassiveType::CalamityMortar => inventory.has_weapon(WeaponType::MissileSwarm) || inventory.has_weapon(WeaponType::FallingLuminary),
                    PassiveType::SporeMushroom => true,
                    PassiveType::TwinPrism => inventory.has_weapon(WeaponType::RunicPrism) || inventory.weapons.len() >= 2,
                    PassiveType::AbyssalBrazier => inventory.has_weapon(WeaponType::CursedChalice) || inventory.has_weapon(WeaponType::FireAura),
                    PassiveType::AbyssalCurseStone => true,
                    PassiveType::MoonDew => inventory.has_weapon(WeaponType::ChronoStasis),
                    PassiveType::GoldenSeal => true,
                    PassiveType::TitanBloodArmor => inventory.has_weapon(WeaponType::VampiricAura) || inventory.has_passive(PassiveType::CrimsonHeartstone),
                    PassiveType::FrenzyIchor => inventory.has_weapon(WeaponType::ExecutionerAxe) || inventory.has_weapon(WeaponType::VampiricAura),
                    PassiveType::MartyrVanguard => inventory.has_passive(PassiveType::SpeedGloves) || inventory.has_weapon(WeaponType::WindBlade),
                };
                let weight = if has_pair { 180.0 } else { 40.0 };
                available.push((PerkChoice::UpgradePassive(ap), weight));
            }
        }
    }

    // 6. ЗАПРЕДЕЛЬНОЕ ВОЗВЫШЕНИЕ (Limit Break после 10-й минуты)
    if available.is_empty() {
        for (i, w) in inventory.weapons.iter().enumerate() {
            let def = crate::content::weapons::get_weapon_def(w.kind);
            available.push((PerkChoice::LimitBreakDamage { weapon_idx: i, name: def.name.to_string() }, 90.0));
            available.push((PerkChoice::LimitBreakCooldown { weapon_idx: i, name: def.name.to_string() }, 70.0));
            available.push((PerkChoice::LimitBreakProjectiles { weapon_idx: i, name: def.name.to_string() }, 85.0));
        }
        available.push((PerkChoice::LimitBreakTitanVigor, 110.0));
        available.push((PerkChoice::LimitBreakAdaptiveArmor, 100.0));
        available.push((PerkChoice::LimitBreakPredatorSpeed, 60.0));
    }

    // Взвешенный выбор 3 уникальных карт без возвращения (Exponential Race: -ln(u) / w)
    crate::core::math::sample_weighted_without_replacement(&available, 3)
}

/// Генерирует до 3 карт на выбор при разрушении Инфернального Обелиска.
/// Предлагает только легендарные реликвии (новые или улучшение уже имеющихся).
pub fn generate_relic_choices(inventory: &BossInventory) -> Vec<PerkChoice> {
    let mut available: Vec<(PerkChoice, f32)> = Vec::new();

    // 1. Улучшение уже имеющихся у босса реликвий (если уровень < MAX_PASSIVE_LEVEL)
    for p in &inventory.passives {
        if crate::content::passives::is_legendary_relic(p.kind) && p.level < MAX_PASSIVE_LEVEL {
            let weight = 160.0 + (p.level as f32 * 15.0);
            available.push((PerkChoice::UpgradePassive(p.kind), weight));
        }
    }

    // 2. Новые легендарные реликвии (если есть свободные слоты < MAX_PASSIVE_SLOTS)
    if inventory.passives.len() < MAX_PASSIVE_SLOTS {
        for &relic in &crate::content::passives::ALL_LEGENDARY_RELICS {
            if !inventory.has_passive(relic) {
                let is_synergy = inventory
                    .weapons
                    .iter()
                    .any(|w| BossInventory::get_evolution_passive_for_weapon(w.kind) == Some(relic));
                let weight = if is_synergy { 280.0 } else { 140.0 };
                available.push((PerkChoice::UpgradePassive(relic), weight));
            }
        }
    }

    // 3. Если реликвий не хватает для 3 карт (например, все получены и прокачаны, либо все слоты забиты)
    if available.len() < 3 {
        for p in &inventory.passives {
            if !crate::content::passives::is_legendary_relic(p.kind) && p.level < MAX_PASSIVE_LEVEL {
                available.push((PerkChoice::UpgradePassive(p.kind), 90.0));
            }
        }
    }

    // 4. Запредельное возвышение (Limit Break), если все 10 слотов забиты и прокачаны
    if available.is_empty() {
        for (i, w) in inventory.weapons.iter().enumerate() {
            let def = crate::content::weapons::get_weapon_def(w.kind);
            available.push((PerkChoice::LimitBreakDamage { weapon_idx: i, name: def.name.to_string() }, 90.0));
            available.push((PerkChoice::LimitBreakCooldown { weapon_idx: i, name: def.name.to_string() }, 70.0));
            available.push((PerkChoice::LimitBreakProjectiles { weapon_idx: i, name: def.name.to_string() }, 85.0));
        }
        available.push((PerkChoice::LimitBreakTitanVigor, 110.0));
        available.push((PerkChoice::LimitBreakAdaptiveArmor, 100.0));
        available.push((PerkChoice::LimitBreakPredatorSpeed, 60.0));
    }

    // Взвешенный выбор 3 уникальных карт без возвращения (Exponential Race: -ln(u) / w)
    crate::core::math::sample_weighted_without_replacement(&available, 3)
}

fn record_perk_announcement(
    presentation: &mut dyn PresentationSink,
    world: &mut World,
    actor: usize,
    pos: Vec2,
    text: String,
    color: Tint,
    scale: f32,
    duration: f32,
    particles: Option<(usize, f32)>,
) {
    world.bosses.boss_inventory[actor].last_chosen_perk = Some(text.clone());
    world.bosses.boss_inventory[actor].perk_announcement_timer = duration;
    presentation.add_floating_text(pos, format_args!("{}", text), color, scale);
    if let Some((count, speed)) = particles {
        presentation.spawn_particles(pos, count, color, speed);
    }
}

pub fn apply_perk_choice(world: &mut World, actor: usize, choice: PerkChoice) {
    apply_perk_choice_with_presentation(&mut NoPresentation, world, actor, choice)
}

pub fn apply_perk_choice_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, actor: usize, choice: PerkChoice) {
    if !matches!(choice, PerkChoice::EvolveWeapon { .. }) { presentation.push_audio(AudioEvent::BossLevelUp); }
    let boss_pos = world.bosses.boss_pos[actor];
    match choice {
        PerkChoice::EvolveWeapon { from, to } => {
            if let Some(w) = world.bosses.boss_inventory[actor].weapons.iter_mut().find(|w| w.kind == from) {
                w.kind = to;
                presentation.push_audio(AudioEvent::Evolve);
                w.is_evolved = true;
                w.damage *= crate::content::weapons::EvolutionRecipe::DAMAGE_MULTIPLIER;
                w.base_cooldown *= crate::content::weapons::EvolutionRecipe::COOLDOWN_MULTIPLIER;

                if presentation.enabled() {
                    let name = crate::content::weapons::get_weapon_def(to).name;
                    record_perk_announcement(presentation,
                        world,
                        actor,
                        boss_pos,
                        format!("ЭВОЛЮЦИЯ: {}!", name),
                        Tint::Gold,
                        1.6,
                        3.5,
                        Some((40, 160.0)),
                    );
                }
            }
        }
        PerkChoice::UpgradeWeapon(kind) => {
            if let Some(w) = world.bosses.boss_inventory[actor].weapons.iter_mut().find(|w| w.kind == kind) {
                w.level += 1;
                (w.damage, w.base_cooldown) = crate::content::weapons::upgrade_weapon_stats(w.damage, w.base_cooldown);
                let new_level = w.level;

                if presentation.enabled() {
                    record_perk_announcement(presentation,
                        world,
                        actor,
                        boss_pos,
                        format!("ОРУЖИЕ +1: {} (Ур. {})", crate::content::weapons::get_weapon_def(kind).name, new_level),
                        Tint::SkyBlue,
                        1.2,
                        2.0,
                        None,
                    );
                }
            } else if world.bosses.boss_inventory[actor].weapons.len() < MAX_WEAPON_SLOTS {
                let weapon = crate::content::weapons::get_weapon_def(kind).initial_slot();
                world.bosses.boss_inventory[actor].weapons.push(weapon);
                if presentation.enabled() {
                    record_perk_announcement(presentation,
                        world,
                        actor,
                        boss_pos,
                        format!("НОВОЕ ОРУЖИЕ: {}", crate::content::weapons::get_weapon_def(kind).name),
                        Tint::Green,
                        1.3,
                        2.5,
                        None,
                    );
                }
            }
        }
        PerkChoice::UpgradePassive(kind) => {
            if let Some(p) = world.bosses.boss_inventory[actor].passives.iter_mut().find(|p| p.kind == kind) {
                p.level += 1;
            } else if world.bosses.boss_inventory[actor].passives.len() < MAX_PASSIVE_SLOTS {
                world.bosses.boss_inventory[actor].passives.push(crate::ecs::components::inventory::PassiveSlot {
                    kind,
                    level: 1,
                });
            }

            // Применяем эффекты пассивки к характеристикам
            match kind {
                PassiveType::GiantHeart => {
                    world.bosses.boss_health[actor].max += 250.0;
                    world.bosses.boss_health[actor].heal(250.0);
                }
                PassiveType::LightArmor => {
                    world.bosses.boss_resistances[actor].flat_armor += 4.0;
                    world.bosses.boss_resistances[actor].physical_res = (world.bosses.boss_resistances[actor].physical_res + 0.06).min(0.60);
                }
                PassiveType::CrimsonHeartstone => {
                    world.bosses.boss_health[actor].max += 150.0;
                    world.bosses.boss_health[actor].heal(150.0);
                }
                PassiveType::TitanAegis => {
                    world.bosses.boss_resistances[actor].flat_armor += 3.0;
                    world.bosses.boss_resistances[actor].physical_res = (world.bosses.boss_resistances[actor].physical_res + 0.04).min(0.70);
                }
                PassiveType::BlessedHeart => {
                    world.bosses.boss_health[actor].max += 150.0;
                    world.bosses.boss_health[actor].heal(150.0);
                }
                PassiveType::SolarRelic => {
                    world.bosses.boss_resistances[actor].fire_res = (world.bosses.boss_resistances[actor].fire_res + 0.15).min(0.85);
                    world.bosses.boss_resistances[actor].holy_res = (world.bosses.boss_resistances[actor].holy_res + 0.15).min(0.85);
                }
                PassiveType::RevivalPhylactery => {
                    world.bosses.boss_resistances[actor].flat_armor += 5.0;
                }
                PassiveType::SporeMushroom => {
                    world.bosses.boss_health[actor].max += 30.0;
                    world.bosses.boss_health[actor].heal(50.0);
                }
                PassiveType::TwinPrism => {
                    for w in &mut world.bosses.boss_inventory[actor].weapons {
                        w.bonus_projectiles += 1;
                    }
                }
                PassiveType::MoonDew => {
                    world.bosses.boss_resistances[actor].poison_res = (world.bosses.boss_resistances[actor].poison_res + 0.12).min(0.85);
                    world.bosses.boss_resistances[actor].ice_res = (world.bosses.boss_resistances[actor].ice_res + 0.12).min(0.85);
                    world.bosses.boss_health[actor].heal(60.0);
                }
                PassiveType::TitanBloodArmor => {
                    world.bosses.boss_resistances[actor].flat_armor += 3.0;
                    world.bosses.boss_resistances[actor].physical_res = (world.bosses.boss_resistances[actor].physical_res + 0.05).min(0.75);
                }
                PassiveType::GoldenSeal => {
                    world.bosses.boss_inventory[actor].magnet_radius += 35.0;
                    world.bosses.boss_health[actor].max += 100.0;
                    world.bosses.boss_health[actor].heal(100.0);
                }
                PassiveType::AbyssalCurseStone => {
                    world.bosses.boss_inventory[actor].xp_to_next_level = (world.bosses.boss_inventory[actor].xp_to_next_level * 0.90).max(20.0);
                }
                _ => {}
            }

            if presentation.enabled() {
                record_perk_announcement(presentation,
                    world,
                    actor,
                    boss_pos,
                    format!("ПАССИВКА: {}", crate::content::passives::get_passive_def(kind).name),
                    Tint::Violet,
                    1.2,
                    2.0,
                    None,
                );
            }
        }
        PerkChoice::LimitBreakDamage { weapon_idx, name } => {
            if let Some(w) = world.bosses.boss_inventory[actor].weapons.get_mut(weapon_idx) {
                w.limit_break_level += 1;
                w.damage *= 1.12;
                if presentation.enabled() {
                    record_perk_announcement(presentation,
                        world,
                        actor,
                        boss_pos,
                        format!("ВОЗВЫШЕНИЕ: {} (+12% Урона)", name),
                        Tint::Gold,
                        1.4,
                        2.5,
                        Some((25, 150.0)),
                    );
                }
            }
        }
        PerkChoice::LimitBreakCooldown { weapon_idx, name } => {
            if let Some(w) = world.bosses.boss_inventory[actor].weapons.get_mut(weapon_idx) {
                w.limit_break_level += 1;
                w.base_cooldown = (w.base_cooldown * 0.94).max(0.12);
                if presentation.enabled() {
                    record_perk_announcement(presentation,
                        world,
                        actor,
                        boss_pos,
                        format!("ВОЗВЫШЕНИЕ: {} (-6% КД)", name),
                        Tint::SkyBlue,
                        1.4,
                        2.5,
                        Some((20, 140.0)),
                    );
                }
            }
        }
        PerkChoice::LimitBreakProjectiles { weapon_idx, name } => {
            if let Some(w) = world.bosses.boss_inventory[actor].weapons.get_mut(weapon_idx) {
                w.limit_break_level += 1;
                w.bonus_projectiles += 1;
                if presentation.enabled() {
                    record_perk_announcement(presentation,
                        world,
                        actor,
                        boss_pos,
                        format!("ВОЗВЫШЕНИЕ: {} (+1 Снаряд)", name),
                        Tint::Orange,
                        1.4,
                        2.5,
                        Some((30, 160.0)),
                    );
                }
            }
        }
        PerkChoice::LimitBreakTitanVigor => {
            let health = &mut world.bosses.boss_health[actor];
            health.max += 160.0;
            health.heal(health.max * 0.25);
            if presentation.enabled() {
                record_perk_announcement(presentation,
                    world,
                    actor,
                    boss_pos,
                    "ВОЗВЫШЕНИЕ: Закалка Титана (+160 HP, Лечение)".to_string(),
                    Tint::Green,
                    1.5,
                    3.0,
                    Some((35, 180.0)),
                );
            }
        }
        PerkChoice::LimitBreakAdaptiveArmor => {
            world.bosses.boss_resistances[actor].flat_armor += 2.0;
            world.bosses.boss_resistances[actor].physical_res = (world.bosses.boss_resistances[actor].physical_res + 0.03).min(0.75);
            world.bosses.boss_resistances[actor].fire_res = (world.bosses.boss_resistances[actor].fire_res + 0.03).min(0.75);
            if presentation.enabled() {
                record_perk_announcement(presentation,
                    world,
                    actor,
                    boss_pos,
                    "ВОЗВЫШЕНИЕ: Адаптивная Броня (+2 Брони, +3% Резисты)".to_string(),
                    Tint::Purple,
                    1.5,
                    3.0,
                    Some((25, 160.0)),
                );
            }
        }
        PerkChoice::LimitBreakPredatorSpeed => {
            world.bosses.boss_inventory[actor].bonus_move_speed_multiplier += 0.08;
            if presentation.enabled() {
                record_perk_announcement(presentation,
                    world,
                    actor,
                    boss_pos,
                    "ВОЗВЫШЕНИЕ: Скорость Хищника (+8% Скорости бега)".to_string(),
                    Tint::Yellow,
                    1.3,
                    2.5,
                    Some((20, 140.0)),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dash_columns_preserve_strict_radius_faction_and_hit_attribution() {
        use crate::ecs::components::combat::{DamageType, Faction};
        use crate::ecs::world::{MobEntity, ProjectileEntity};
        let mut world = World::seeded(410, true);
        let target = Vec2::new(1180.0, 1000.0);
        world.bosses.boss_pos[0] = target - Vec2::new(180.0, 0.0);
        world.projectiles.clear();
        world.mobs.clear();
        for (slot, (dx, faction)) in [(129.0, Faction::Director), (130.0, Faction::Director), (0.0, Faction::Boss), (400.0, Faction::Director)].into_iter().enumerate() {
            let pos = target + Vec2::new(dx, 0.0);
            world.projectiles.push(ProjectileEntity {
                id: slot + 1, pos, prev_pos: pos, vel: Vec2::Y, radius: 9.0, damage: 3.0,
                damage_type: DamageType::Fire, armor_penetration: 0.0, pierce: 2,
                lifetime: 1.0, faction, owner_boss_id: None, homing_strength: 0.0, source_weapon: None,
            });
        }
        for (slot, (dx, living, immune)) in [(0.0, true, false), (30.0, true, true), (50.0, false, false), (90.0, true, false)].into_iter().enumerate() {
            let mut mob = MobEntity::new_test(slot + 10, target + Vec2::new(dx, 0.0), 1);
            mob.health.current = if living { 110.0 } else { 0.0 };
            mob.knockback_immune = immune;
            world.mobs.push(mob);
        }
        world.rebuild_spatial_grid();
        let owner = world.bosses.id[0];
        let rng = world.simulation_rng_preview();
        let expected_shots: Vec<_> = world.projectiles.iter().map(|row| {
            let hit = row.faction == Faction::Director && row.pos.distance_squared(target) < 130.0 * 130.0;
            (row.id, if hit { 0.0 } else { row.lifetime }, if hit { 0 } else { row.pierce }, row.damage)
        }).collect();
        resolve_boss_dash(&mut world, 0, Vec2::X);
        assert_eq!(world.bosses.boss_pos[0], target);
        assert_eq!(world.projectiles.iter().map(|row| (row.id, row.lifetime, row.pierce, row.damage)).collect::<Vec<_>>(), expected_shots);
        assert_eq!(world.mobs.iter().map(|row| (row.health.current, row.last_hit_boss_id, row.knockback_vel)).collect::<Vec<_>>(),
            vec![(30.0, Some(owner), Vec2::X * 240.0), (30.0, Some(owner), Vec2::ZERO), (0.0, None, Vec2::ZERO), (110.0, None, Vec2::ZERO)]);
        assert_eq!(world.simulation_rng_preview(), rng);
    }

    #[test]
    fn test_mobs_pursue_boss_via_direct_shortest_path() {
        let mut world = World::new();
        world.bosses.boss_pos[0] = Vec2::new(10000.0, 8000.0);
        world.bosses.boss_vel[0] = Vec2::new(150.0, -100.0); // босс активно бежит

        // Спавним мобов разных тиров в разных направлениях
        crate::content::mobs::spawn_single_mob_at_pos(&mut world, 1, Vec2::new(10500.0, 8000.0)); // Tier 1: справа
        crate::content::mobs::spawn_single_mob_at_pos(&mut world, 2, Vec2::new(9500.0, 8000.0));  // Tier 2 (гончие): слева
        crate::content::mobs::spawn_single_mob_at_pos(&mut world, 3, Vec2::new(10000.0, 8400.0)); // Tier 3 (стрелки): снизу
        crate::content::mobs::spawn_single_mob_at_pos(&mut world, 7, Vec2::new(10000.0, 7600.0)); // Tier 7 (элементали): сверху
        crate::content::mobs::spawn_single_mob_at_pos(&mut world, 3, Vec2::new(10000.0, 8300.0));
        crate::content::mobs::spawn_single_mob_at_pos(&mut world, 7, Vec2::new(10000.0, 7700.0));

        crate::ecs::systems::movement::update_movement(&mut world, 0.05);

        for mob in world.mobs.iter() {
            if matches!(mob.tier, 3 | 7) && (mob.pos.y - 8000.).abs() < 325. {
                assert_eq!(mob.vel, Vec2::ZERO, "Already in range");
                continue;
            }
            let direct_to_boss = (world.bosses.boss_pos[0] - mob.pos).normalize();
            let mob_heading = mob.vel.normalize_or_zero();
            let cosine = mob_heading.dot(direct_to_boss);
            assert!(
                cosine > 0.99,
                "Моб тира {} должен бежать строго по кратчайшей прямой к боссу! Косинус: {:.4}, vel: {:?}",
                mob.tier,
                cosine,
                mob.vel
            );
        }
    }

    #[test]
    fn test_boss_ai_policy_fl_autonomy() {
        let mut world = World::new();
        let models = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../models");
        world.boss_model = crate::ai::load_models_for_training(&models).unwrap().0;

        let initial_pos = world.bosses.boss_pos[0];
        update_boss_ai(&mut world, 0, 0.05);

        // Босс под управлением модели FL обновляет свое состояние и скорость в соответствии с политикой
        assert!(world.bosses.boss_policy_has_cached_action[0]);
        assert_ne!(world.bosses.boss_pos[0], initial_pos);
    }
}
