use crate::presentation::*;
use glam::Vec2;
#[cfg(feature = "allocation-profile")]
use crate::audit_timing::{Section, scope};
use crate::core::rand;
use crate::ai::models::{BossModel, DirectorModel};
use crate::ai::neural_net::{DirectorActionContext, DirectorDecision};
use crate::content::mobs::{get_squad_config, spawn_squad_in_sector};
use crate::content::structures::{
    can_place_blood_altar, spawn_blood_altar, spawn_blood_altar_with_presentation, BLOOD_ALTAR_COST,
};
use crate::core::{MAP_HEIGHT, MAP_WIDTH};
use crate::core::time::{FIXED_SIM_DT, MatchRules};
use crate::ecs::systems::tick::{self, step_match};
use crate::ecs::world::World;

#[derive(Clone, Debug)]
pub struct MatchResult {
    pub survival_time: f32,
    pub boss_level: u32,
    pub boss_won: bool,
    pub damage_dealt_to_boss: f32,
    pub boss_max_health: f32,
    pub altars_built: usize,
    pub altars_destroyed: usize,
    pub obelisks_deactivated: usize,
    pub total_altar_uptime_seconds: f32,
    pub director_points_spent: f32,
    pub director_points_unspent: f32,
    pub mobs_spawned_by_tier: [usize; 16],
    pub director_grades: (u32, u32, u32),
    pub total_meditation_time: f32,
    pub distance_walked: f32,
    pub boss_dashes: usize,
    pub boss_damage_stats: crate::ecs::components::inventory::BossDamageStats,
    pub final_weapons: Vec<(crate::ecs::components::inventory::WeaponType, u8)>,
    pub final_passives: Vec<(crate::ecs::components::inventory::PassiveType, u8)>,
    pub living_bosses: usize,
    pub total_bosses: usize,
    /// Лимит длительности матча (для нормализации фитнеса между поколениями).
    pub match_cap: f32,
    /// Seed матча: позволяет воспроизвести любой результат.
    pub seed: u64,
}

/// Выполняет один раунд автономной ускоренной симуляции сражения без рендеринга.
///
/// `seed` детерминирует весь матч: одинаковые модели + одинаковый seed дают
/// идентичный результат при любом количестве потоков Rayon.
pub fn run_headless_simulation(
    boss_model: &BossModel,
    director_model: &DirectorModel,
    seed: u64,
    rules: MatchRules,
) -> MatchResult {
    run_headless_simulation_with_boss_count(
        boss_model,
        director_model,
        seed,
        rules,
        1,
    )
}

pub fn run_headless_simulation_with_boss_count(
    boss_model: &BossModel,
    director_model: &DirectorModel,
    seed: u64,
    rules: MatchRules,
    boss_count: usize,
) -> MatchResult {
    run_headless_simulation_with_frame_recorder(
        boss_model,
        director_model,
        seed,
        rules,
        boss_count,
        |_| {},
    )
}

pub fn run_headless_simulation_collecting_frames(
    boss_model: &BossModel,
    director_model: &DirectorModel,
    seed: u64,
    rules: MatchRules,
    boss_count: usize,
) -> (MatchResult, Vec<Vec<[usize; 2]>>) {
    let initial_capacity = rules.cap_ticks().min(MatchRules::default().cap_ticks()) as usize;
    let mut frames = Vec::with_capacity(initial_capacity);
    let result = run_headless_simulation_with_frame_recorder(
        boss_model,
        director_model,
        seed,
        rules,
        boss_count,
        |world| {
            let mut active = world
                .spatial_grid
                .active_coords()
                .into_iter()
                .map(|(cx, cy)| [cx, cy])
                .collect::<Vec<[usize; 2]>>();
            let cell_size = crate::core::spatial_grid::CELL_SIZE;
            let bx = ((world.bosses.boss_pos[0].x + cell_size * 2.0) / cell_size) as usize;
            let by = ((world.bosses.boss_pos[0].y + cell_size * 2.0) / cell_size) as usize;
            if !active.contains(&[bx, by]) {
                active.push([bx, by]);
            }
            frames.push(active);
        },
    );
    (result, frames)
}

pub fn run_headless_simulation_with_frame_recorder<F>(
    boss_model: &BossModel,
    director_model: &DirectorModel,
    seed: u64,
    rules: MatchRules,
    boss_count: usize,
    on_frame: F,
) -> MatchResult
where
    F: FnMut(&World),
{
    run_headless_simulation_inner(boss_model, director_model, seed, rules, boss_count, |_| {}, on_frame)
}

#[cfg(feature = "sensor-ablation")]
pub(crate) fn run_headless_simulation_with_audit_setup(
    boss_model: &BossModel,
    director_model: &DirectorModel,
    seed: u64,
    rules: MatchRules,
    boss_count: usize,
    setup: impl FnOnce(&mut World),
) -> MatchResult {
    run_headless_simulation_inner(
        boss_model,
        director_model,
        seed,
        rules,
        boss_count,
        |world| {
            world.run_authoritative(setup);
            world.rebuild_spatial_grid();
        },
        |_| {},
    )
}

fn run_headless_simulation_inner(
    boss_model: &BossModel,
    director_model: &DirectorModel,
    seed: u64,
    rules: MatchRules,
    boss_count: usize,
    setup: impl FnOnce(&mut World),
    mut on_frame: impl FnMut(&World),
) -> MatchResult {
    let mut world = World::seeded(seed, true);
    world.match_rules = rules;
    world.boss_model = Some({
        #[cfg(feature = "allocation-profile")]
        let _timing = scope(Section::PolicyClone);
        boss_model.clone()
    });
    let boss_count = boss_count.clamp(1, crate::ecs::world::MAX_BOSSES);
    if boss_count > 1 {
        let angle = 0.0f32;
        let offset = Vec2::new(angle.cos(), angle.sin()) * 140.0;
        world.bosses.boss_pos[0] = Vec2::new(MAP_WIDTH * 0.5, MAP_HEIGHT * 0.5) + offset;
    }
    for player_index in 1..boss_count {
        let angle = player_index as f32 * std::f32::consts::TAU / boss_count as f32;
        let offset = Vec2::new(angle.cos(), angle.sin()) * 140.0;
        world.add_coop_boss(
            player_index as u8 + 1,
            Vec2::new(MAP_WIDTH * 0.5, MAP_HEIGHT * 0.5) + offset,
            format!("AI-{}", player_index + 1),
            (player_index % 5) as u8,
        );
    }

    let dt = FIXED_SIM_DT;
    let mut altars_built = 1;
    let mut total_altar_uptime_seconds = 0.0f32;
    let mut total_meditation_time = 0.0f32;
    let mut total_distance_walked = 0.0f32;
    let mut total_dashes = 0usize;
    let mut mobs_spawned_by_tier = [0usize; 16];

    // Начальный алтарь
    spawn_blood_altar(&mut world, Vec2::new(MAP_WIDTH * 0.5 - 280.0, MAP_HEIGHT * 0.5));
    crate::content::structures::spawn_corner_obelisks(&mut world);
    setup(&mut world);

    while !tick::match_finished(&world) {
        let outcome = step_match(&mut world, None, |world| {
            run_director_decision(
                &mut NoPresentation,
                world,
                world.game_time,
                director_model,
                &mut altars_built,
                &mut mobs_spawned_by_tier,
            );
        }).expect("headless match is not paused");
        total_distance_walked += outcome.distance_walked;
        total_dashes += outcome.dashes;
        total_meditation_time += outcome.meditating_bosses as f32 * dt;
        on_frame(&world);

        // Учитываем только алтари: стены и обелиски не должны раздувать награду за uptime.
        for _ in world.structures.living_altar_slots() {
            total_altar_uptime_seconds += dt;
        }
    }

    let boss_won = world.any_boss_alive();
    let living_bosses = (if world.bosses.boss_health[0].is_alive() { 1 } else { 0 })
        + world.bosses.others().filter(|player| player.boss_health.is_alive()).count();
    let total_bosses = world.boss_player_count();
    let total_levels = world.bosses.boss_inventory[0].level as usize
        + world.bosses.others().map(|player| player.boss_inventory.level as usize).sum::<usize>();
    let final_level = (total_levels / world.boss_player_count()) as u32;
    let dmg_to_boss = world.total_damage_dealt_to_boss;
    let (director_grades, points_spent, points_unspent) = world
        .directors
        .first()
        .map(|d| {
            (
                (d.grade_fury, d.grade_carapace, d.grade_pestilence),
                d.total_points_spent,
                d.points,
            )
        })
        .unwrap_or(((0, 0, 0), 0.0, 0.0));
    let final_weapons = world.bosses.boss_inventory[0].weapons.iter().map(|w| (w.kind, w.level)).collect();
    let final_passives = world.bosses.boss_inventory[0].passives.iter().map(|p| (p.kind, p.level)).collect();
    MatchResult {
        survival_time: world.game_time,
        boss_level: final_level,
        boss_won,
        damage_dealt_to_boss: dmg_to_boss,
        boss_max_health: world.bosses.boss_health[0].max + world.bosses.others().map(|player| player.boss_health.max).sum::<f32>(),
        altars_built,
        altars_destroyed: world.boss_altars_destroyed_total,
        obelisks_deactivated: world.boss_obelisks_deactivated_total,
        total_altar_uptime_seconds,
        director_points_spent: points_spent,
        director_points_unspent: points_unspent,
        mobs_spawned_by_tier,
        director_grades,
        total_meditation_time,
        distance_walked: total_distance_walked,
        boss_dashes: total_dashes,
        boss_damage_stats: world.bosses.boss_inventory[0].damage_stats.clone(),
        final_weapons,
        final_passives,
        living_bosses,
        total_bosses,
        match_cap: rules.cap_seconds(),
        seed,
    }
}

/// Один такт решений Директора. Возвращает всё через `world` и счётчики.
fn run_director_decision(
    presentation: &mut dyn PresentationSink,
    world: &mut World,
    sim_time: f32,
    model: &DirectorModel,
    altars_built: &mut usize,
    mobs_spawned_by_tier: &mut [usize; 16],
) {
    let obs = crate::ai::sensors::extract_director_observations(world, sim_time);

    if let Some(ref net) = model.neural_net {
        let ctx = build_director_context(world);
        let decision = net.forward(&obs, &ctx);

        apply_neural_director_decision(presentation, world, decision, altars_built, mobs_spawned_by_tier);
    } else {
        run_director_fallback(presentation, world, model, altars_built, mobs_spawned_by_tier);
    }
}

fn apply_neural_director_decision(
    presentation: &mut dyn PresentationSink,
    world: &mut World,
    decision: DirectorDecision,
    altars_built: &mut usize,
    mobs_spawned_by_tier: &mut [usize; 16],
) {
    // 1. Постройка Алтаря Крови: использует выбранную нейросетью позицию слота (altar_target_pos)
    if decision.should_build_altar {
        let target_pos = decision.altar_target_pos;
        if can_place_blood_altar(world, target_pos) {
            let altar_tier = decision.altar_tier;
            let altar_cost = crate::content::structures::altar_cost(altar_tier);
            let altar_cd = crate::content::structures::altar_cooldown(altar_tier);
            let spent = world
                .directors
                .first_mut()
                .map(|mut d| {
                    if d.altar_cooldown_for_tier(altar_tier) <= 0.0 && d.spend_points(altar_cost) {
                        d.set_altar_cooldown_for_tier(altar_tier, altar_cd);
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);

            if spent && crate::content::structures::try_spawn_tier_altar_with_presentation(presentation, world, target_pos, altar_tier) {
                presentation.push_audio(AudioEvent::build(altar_tier));
                *altars_built += 1;
            }
        }
    }

    // 2. Единая экономическая голова
    match decision.target_action {
        0 => {}
        1..=16 => {
            let tier = decision.target_action as u8;
            let config = get_squad_config(tier);
            let can_spawn = world.directors.first().map_or(false, |d| {
                d.total_points_spent >= config.unlock_spent_threshold
                    && d.points >= config.cost
                    && d.squad_cooldowns[(tier - 1) as usize] <= 0.0
            });
            if can_spawn {
                let paid = world
                    .directors
                    .first_mut()
                    .map(|mut d| {
                        if d.spend_points(config.cost) {
                            *d.time_since_last_spawn = 0.0;
                            d.squad_cooldowns[(tier - 1) as usize] = config.cooldown;
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false);
                if paid {
                    spawn_squad_in_sector(world, tier, decision.spawn_sector);
                    presentation.push_audio(AudioEvent::call(tier));
                    mobs_spawned_by_tier[(tier - 1) as usize] += config.count * world.living_boss_count();
                }
            }
        }
        17 => {
            if let Some(mut director) = world.directors.first_mut() {
                if *director.grade_fury < crate::ecs::world::MAX_DIRECTOR_GRADE {
                    let cost = 100.0 * (*director.grade_fury as f32 + 1.0);
                    if director.spend_points(cost) {
                        *director.grade_fury += 1;
                        presentation.push_audio(AudioEvent::Fury);
                    }
                }
            }
        }
        18 => {
            let mut upgraded = false;
            if let Some(mut director) = world.directors.first_mut() {
                if *director.grade_carapace < crate::ecs::world::MAX_DIRECTOR_GRADE {
                    let cost = 120.0 * (*director.grade_carapace as f32 + 1.0);
                    if director.spend_points(cost) {
                        *director.grade_carapace += 1;
                        presentation.push_audio(AudioEvent::Carapace);
                        upgraded = true;
                    }
                }
            }
            if upgraded {
                crate::content::structures::upgrade_structure_carapace(world, 1);
            }
        }
        19 => {
            if let Some(mut director) = world.directors.first_mut() {
                if *director.grade_pestilence < crate::ecs::world::MAX_DIRECTOR_GRADE {
                    let cost = 150.0 * (*director.grade_pestilence as f32 + 1.0);
                    if director.spend_points(cost) {
                        *director.grade_pestilence += 1;
                        presentation.push_audio(AudioEvent::Plague);
                    }
                }
            }
        }
        _ => {}
    }
}

/// Runs one AI Director action for a live match using the same policy and action masks as training.
pub fn update_director_policy(world: &mut World, sim_time: f32, model: &DirectorModel) {
    update_director_policy_with_presentation(&mut NoPresentation, world, sim_time, model)
}

pub fn update_director_policy_with_presentation(presentation: &mut dyn PresentationSink, world: &mut World, sim_time: f32, model: &DirectorModel) {
    let mut altars_built = 0usize;
    let mut mobs_spawned_by_tier = [0usize; 16];
    run_director_decision(
        presentation,
        world,
        sim_time,
        model,
        &mut altars_built,
        &mut mobs_spawned_by_tier,
    );
}

fn build_director_context(world: &World) -> DirectorActionContext {
    let director = world.directors.first();
    DirectorActionContext {
        points: director.map_or(0.0, |d| d.points),
        total_points_spent: director.map_or(0.0, |d| d.total_points_spent),
        altar_cooldown: director.map_or(0.0, |d| d.altar_cooldown),
        altar_cost: BLOOD_ALTAR_COST,
        altar_tier_cooldowns: std::array::from_fn(|index| {
            director.map_or(0.0, |d| d.altar_cooldown_for_tier(index as u8 + 1))
        }),
        altar_tier_costs: std::array::from_fn(|index| {
            crate::content::structures::altar_cost(index as u8 + 1)
        }),
        grade_fury: director.map_or(0, |d| d.grade_fury),
        grade_carapace: director.map_or(0, |d| d.grade_carapace),
        grade_pestilence: director.map_or(0, |d| d.grade_pestilence),
        squad_cooldowns: director.map_or([0.0; 16], |d| d.squad_cooldowns),
        valid_altar_slots: crate::ai::sensors::director_altar_slot_mask(world),
    }
}

/// Старое весовое поведение Директора для моделей без нейросети.
fn run_director_fallback(
    presentation: &mut dyn PresentationSink,
    world: &mut World,
    model: &DirectorModel,
    altars_built: &mut usize,
    mobs_spawned_by_tier: &mut [usize; 16],
) {
    let (points, spent, cooldown, squad_cooldowns) = world
        .directors
        .first()
        .map(|d| (d.points, d.total_points_spent, d.altar_cooldown, d.squad_cooldowns))
        .unwrap_or((0.0, 0.0, 0.0, [0.0; 16]));

    // 1. Алтарь
    if cooldown <= 0.0
        && points >= BLOOD_ALTAR_COST
        && rand::gen_range(0.0, 1.0) < model.altar_build_priority
    {
        let mut placed = false;
        for _ in 0..8 {
            let angle = rand::gen_range(0.0, std::f32::consts::TAU);
            let dist = rand::gen_range(350.0, 750.0);
            let candidate = (world.bosses.boss_pos[0]
                + Vec2::new(angle.cos() * dist, angle.sin() * dist))
            .clamp(Vec2::new(60.0, 60.0), Vec2::new(MAP_WIDTH - 60.0, MAP_HEIGHT - 60.0));
            if can_place_blood_altar(world, candidate) {
                if let Some(mut director) = world.directors.first_mut() {
                    if director.spend_points(BLOOD_ALTAR_COST) {
                        *director.altar_cooldown = *director.altar_max_cooldown;
                        spawn_blood_altar_with_presentation(presentation, world, candidate);
                        presentation.push_audio(AudioEvent::Build01);
                        placed = true;
                        break;
                    }
                }
            }
        }
        if placed {
            *altars_built += 1;
        }
    }

    // 2. Отряд по весам
    let remaining = world.directors.first().map_or(0.0, |d| d.points);
    let mut eligible = Vec::with_capacity(16);
    let mut total_weight = 0.0f32;
    for (tier_idx, &w) in model.squad_spawn_weights.iter().enumerate() {
        if tier_idx >= 16 {
            break;
        }
        let config = get_squad_config((tier_idx + 1) as u8);
        if spent >= config.unlock_spent_threshold
            && remaining >= config.cost
            && squad_cooldowns[tier_idx] <= 0.0
            && w > 0.0
        {
            eligible.push((tier_idx + 1, config.cost, config.count, config.cooldown, w));
            total_weight += w;
        }
    }

    if total_weight > 0.0 {
        let mut roll = rand::gen_range(0.0, total_weight);
        let chosen = eligible
            .iter()
            .copied()
            .find(|(_, _, _, _, w)| {
                if roll <= *w {
                    true
                } else {
                    roll -= *w;
                    false
                }
            });

        if let Some((tier, cost, count, cooldown, _)) = chosen {
            let paid = world
                .directors
                .first_mut()
                .map(|mut d| {
                    if d.spend_points(cost) {
                        *d.time_since_last_spawn = 0.0;
                        d.squad_cooldowns[tier - 1] = cooldown;
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
            if paid {
                let sector = rand::gen_range(0usize, 8);
                spawn_squad_in_sector(world, tier as u8, sector);
                presentation.push_audio(AudioEvent::call(tier as u8));
                mobs_spawned_by_tier[tier - 1] += count * world.living_boss_count();
            }
        }
    }

    // 3. Грейды: выравниваем отстающие
    let carapace_before = world.directors.first().map_or(0, |d| d.grade_carapace);
    if let Some(mut director) = world.directors.first_mut() {
        let fury_cost = 100.0 * (*director.grade_fury as f32 + 1.0);
        let carapace_cost = 120.0 * (*director.grade_carapace as f32 + 1.0);
        let pestilence_cost = 150.0 * (*director.grade_pestilence as f32 + 1.0);

        if *director.points >= pestilence_cost
            && *director.grade_pestilence < crate::ecs::world::MAX_DIRECTOR_GRADE
            && *director.grade_pestilence <= *director.grade_fury
        {
            if director.spend_points(pestilence_cost) {
                *director.grade_pestilence += 1;
                presentation.push_audio(AudioEvent::Plague);
            }
        } else if *director.points >= carapace_cost
            && *director.grade_carapace < crate::ecs::world::MAX_DIRECTOR_GRADE
            && *director.grade_carapace <= *director.grade_fury
        {
            if director.spend_points(carapace_cost) {
                *director.grade_carapace += 1;
                presentation.push_audio(AudioEvent::Carapace);
            }
        } else if *director.points >= fury_cost
            && *director.grade_fury < crate::ecs::world::MAX_DIRECTOR_GRADE
            && director.spend_points(fury_cost)
        {
            *director.grade_fury += 1;
            presentation.push_audio(AudioEvent::Fury);
        }
    }
    let carapace_after = world.directors.first().map_or(0, |d| d.grade_carapace);
    crate::content::structures::upgrade_structure_carapace(
        world,
        carapace_after.saturating_sub(carapace_before),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::neural_net::DirectorBrainNet;
    use crate::content::structures::{altar_cooldown, altar_cost, spawn_tier_altar, try_spawn_tier_altar};
    use crate::ecs::world::MAX_DIRECTOR_GRADE;

    // Positive logits select the requested action when the production mask allows it.
    fn force_director_preference(economy_action: usize, altar_tier: Option<u8>) -> DirectorModel {
        let mut model = DirectorModel::default();
        let net = model.neural_net.as_mut().unwrap();
        net.decay(1.0);
        net.b_econ.fill(-8.0);
        net.b_econ[0] = 0.0;
        net.b_econ[economy_action] = 8.0;
        net.b_altar[0] = if altar_tier.is_some() { 8.0 } else { -8.0 };
        if let Some(tier) = altar_tier {
            net.b_altar[3 + usize::from(tier - 1)] = 8.0;
        }
        model
    }

    fn forecast(world: &World, model: &DirectorModel) -> DirectorDecision {
        model.neural_net.as_ref().unwrap().forward(
            &crate::ai::sensors::extract_director_observations(world, world.game_time),
            &build_director_context(world),
        )
    }

    fn commit(world: &mut World, decision: DirectorDecision) -> (usize, [usize; 16]) {
        let mut altars = 0;
        let mut spawned = [0; 16];
        world.run_authoritative(|world| {
            apply_neural_director_decision(&mut NoPresentation, world, decision, &mut altars, &mut spawned);
        });
        (altars, spawned)
    }

    #[test]
    fn director_mask_matches_squad_commit_at_price_unlock_and_cooldown_boundaries() {
        for tier in 1..=16u8 {
            let config = get_squad_config(tier);
            let index = usize::from(tier - 1);
            let action = usize::from(tier);
            let model = force_director_preference(action, None);
            let price = config.cost;
            let unlock = config.unlock_spent_threshold;
            for (points, spent, cooldown, expected) in [
                (price, unlock, 0.0, true),
                (price - 0.5, unlock, 0.0, false),
                (price, unlock, FIXED_SIM_DT, false),
                (price, (unlock - 1.0).max(0.0), 0.0, unlock == 0.0),
            ] {
                let mut world = World::seeded(53, true);
                let d = world.directors.row_mut(0);
                *d.points = points;
                *d.total_points_spent = spent;
                d.squad_cooldowns[index] = cooldown;
                let income = *d.income_rate;
                let policy = forecast(&world, &model);
                assert_eq!(policy.target_action, if expected { action } else { 0 }, "tier {tier}");
                let (altars, spawned) = commit(&mut world, DirectorDecision {
                    target_action: action, ..policy
                });
                let paid = if expected { price } else { 0.0 };
                let d = world.directors.row(0);
                assert_eq!(altars, 0);
                assert_eq!(spawned[index], if expected { config.count } else { 0 });
                assert_eq!(world.mobs.len(), spawned[index]);
                assert_eq!(d.points, points - paid);
                assert_eq!(d.total_points_spent, spent + paid);
                assert_eq!(d.income_rate, income + paid * 0.02);
                assert_eq!(d.squad_cooldowns[index], if expected { config.cooldown } else { cooldown });
            }
        }
    }

    #[test]
    fn director_mask_matches_grade_commit_at_price_and_cap_boundaries() {
        for (index, price_per_grade) in [100.0, 120.0, 150.0].into_iter().enumerate() {
            let action = 17 + index;
            let model = force_director_preference(action, None);
            for (grade, points, expected) in [
                (0, price_per_grade, true),
                (0, price_per_grade - 0.5, false),
                (MAX_DIRECTOR_GRADE - 1, price_per_grade * MAX_DIRECTOR_GRADE as f32, true),
                (MAX_DIRECTOR_GRADE, price_per_grade * (MAX_DIRECTOR_GRADE + 1) as f32, false),
            ] {
                let mut world = World::seeded(54, true);
                let d = world.directors.row_mut(0);
                *d.points = points;
                let grades = [&mut *d.grade_fury, &mut *d.grade_carapace, &mut *d.grade_pestilence];
                *grades.into_iter().nth(index).unwrap() = grade;
                let policy = forecast(&world, &model);
                assert_eq!(policy.target_action, if expected { action } else { 0 });
                assert_eq!(commit(&mut world, DirectorDecision { target_action: action, ..policy }), (0, [0; 16]));
                let d = world.directors.row(0);
                let mut expected_grades = [0; 3];
                expected_grades[index] = grade + u32::from(expected);
                assert_eq!([d.grade_fury, d.grade_carapace, d.grade_pestilence], expected_grades);
                assert_eq!(d.points, if expected { 0.0 } else { points });
            }
        }
    }

    #[test]
    fn director_mask_matches_altar_commit_at_price_and_cooldown_boundaries() {
        for tier in 1..=16u8 {
            let model = force_director_preference(0, Some(tier));
            let cost = altar_cost(tier);
            for (points, cooldown, expected) in [
                (cost, 0.0, true), (cost - 0.5, 0.0, false), (cost, FIXED_SIM_DT, false),
            ] {
                let mut world = World::seeded(55, true);
                let mut d = world.directors.row_mut(0);
                *d.points = points;
                for blocked in 1..=16u8 {
                    d.set_altar_cooldown_for_tier(blocked, 2.0);
                }
                d.set_altar_cooldown_for_tier(tier, cooldown);
                let policy = forecast(&world, &model);
                assert_eq!(policy.should_build_altar, expected, "tier {tier}");
                if expected {
                    assert_eq!(policy.altar_tier, tier);
                }
                let pos = policy.altar_target_pos;
                let structure_count = world.structures.len();
                let (built, _) = commit(&mut world, DirectorDecision {
                    should_build_altar: true, altar_tier: tier, ..policy
                });
                let d = world.directors.row(0);
                assert_eq!(built, usize::from(expected));
                assert_eq!(world.structures.len(), structure_count + built);
                if expected {
                    let structure = world.structures.last().unwrap();
                    assert_eq!(structure.pos, pos);
                    assert_eq!(crate::content::structures::altar_tier_from_structure_type(structure.structure_type), Some(tier));
                }
                assert_eq!(d.points, if expected { 0.0 } else { points });
                assert_eq!(d.altar_cooldown_for_tier(tier), if expected { altar_cooldown(tier) } else { cooldown });
            }
        }
    }

    #[test]
    fn director_mask_matches_shared_geometry_and_retargets_when_preferred_slot_is_blocked() {
        let mut world = World::seeded(56, true);
        world.structures.clear();
        for slot in 0..25 {
            let pos = DirectorBrainNet::altar_slot_position(slot);
            assert!(build_director_context(&world).valid_altar_slots[slot]);
            assert!(try_spawn_tier_altar(&mut world, pos, 1));
            assert!(!build_director_context(&world).valid_altar_slots[slot]);
            assert!(!try_spawn_tier_altar(&mut world, pos, 1));
        }

        world.directors.points[0] = altar_cost(1);
        let model = force_director_preference(0, Some(1));
        let policy = forecast(&world, &model);
        assert!(!policy.should_build_altar);
        assert_eq!(policy.altar_target_pos, DirectorBrainNet::altar_slot_position(12));
        let (built, _) = commit(&mut world, DirectorDecision { should_build_altar: true, ..policy });
        assert_eq!(built, 0);
        assert_eq!(world.directors.points[0], altar_cost(1));
        let economical = forecast(&world, &force_director_preference(1, Some(1)));
        assert!(!economical.should_build_altar);
        assert_eq!(economical.target_action, 1, "an invalid altar cannot reserve budget");

        world.structures.health[0].current = 0.0;
        world.structures.health[6].current = 0.0;
        let mask = build_director_context(&world).valid_altar_slots;
        assert_eq!(mask, std::array::from_fn(|slot| slot == 0 || slot == 6));
        let policy = forecast(&world, &model);
        assert!(policy.should_build_altar);
        assert_eq!(policy.altar_target_pos, DirectorBrainNet::altar_slot_position(6));
        assert_eq!(commit(&mut world, policy).0, 1);
    }

    #[test]
    fn director_mask_matches_post_altar_budget_for_squads_and_upgrades() {
        let altar = altar_cost(1);
        for action in [1, 8, 16, 17, 18, 19] {
            let model = force_director_preference(action, Some(1));
            let (cost, unlock) = match action {
                1..=16 => {
                    let config = get_squad_config(action as u8);
                    (config.cost, config.unlock_spent_threshold)
                }
                upgrade => ([100.0, 120.0, 150.0][upgrade - 17], 0.0),
            };
            for buffer in [0.0, 0.5] {
                let mut world = World::seeded(57, true);
                let points = altar + cost - buffer;
                world.directors.points[0] = points;
                world.directors.total_points_spent[0] = unlock;
                let policy = forecast(&world, &model);
                assert!(policy.should_build_altar);
                assert_eq!(policy.altar_tier, 1);
                assert_eq!(policy.target_action, if buffer == 0.0 { action } else { 0 });
                assert_eq!(commit(&mut world, DirectorDecision { target_action: action, ..policy }).0, 1);
                let charged = if buffer == 0.0 { altar + cost } else { altar };
                assert_eq!(world.directors.points[0], points - charged);
                assert_eq!(world.directors.total_points_spent[0], unlock + charged);
            }
        }
    }

    #[test]
    fn director_mask_audits_unlock_crossed_by_the_same_decisions_altar() {
        for tier in 2..=16u8 {
            let mut world = World::seeded(58, true);
            let squad = get_squad_config(tier);
            let d = world.directors.row_mut(0);
            *d.points = squad.cost + altar_cost(1);
            *d.total_points_spent = squad.unlock_spent_threshold - altar_cost(1);
            let policy = forecast(&world, &force_director_preference(usize::from(tier), Some(1)));
            assert!(policy.should_build_altar);
            assert_eq!(policy.altar_tier, 1);
            // The v12 mask uses spent before the altar. The commit uses spent after it.
            assert_eq!(policy.target_action, 0, "tier {tier}");
            let (built, spawned) = commit(&mut world, DirectorDecision {
                target_action: usize::from(tier), ..policy
            });
            assert_eq!(built, 1);
            assert_eq!(spawned[usize::from(tier - 1)], squad.count);
            assert_eq!(world.directors.points[0], 0.0);
            assert_eq!(world.directors.total_points_spent[0], squad.unlock_spent_threshold + squad.cost);
        }

        let mut world = World::seeded(58, true);
        let squad = get_squad_config(2);
        world.directors.points[0] = squad.cost + altar_cost(1);
        world.directors.total_points_spent[0] = squad.unlock_spent_threshold - altar_cost(1);
        let mut fallback = DirectorModel::default();
        fallback.neural_net = None;
        fallback.altar_build_priority = 1.0;
        fallback.squad_spawn_weights.fill(0.0);
        fallback.squad_spawn_weights[1] = 1.0;
        let mut built = 0;
        let mut spawned = [0; 16];
        world.run_authoritative(|world| {
            run_director_decision(&mut NoPresentation, world, 0.0, &fallback, &mut built, &mut spawned);
        });
        assert_eq!(built, 1);
        assert_eq!(spawned, [0; 16], "the fallback also checks spent before the altar");
        assert_eq!(world.directors.total_points_spent[0], squad.unlock_spent_threshold);
        assert_eq!(world.directors.points[0], squad.cost);
    }

    #[test]
    fn director_mask_audits_manual_squad_command_when_ai_disallows_it() {
        use crate::protocol::commands::Command;

        let tier = 2;
        let squad = get_squad_config(tier);
        let mut world = World::seeded(58, true);
        let d = world.directors.row_mut(0);
        *d.points = squad.cost;
        *d.total_points_spent = 0.0;
        d.squad_cooldowns[usize::from(tier - 1)] = FIXED_SIM_DT;
        let director_id = *d.id;
        let model = force_director_preference(usize::from(tier), None);
        assert_eq!(forecast(&world, &model).target_action, 0);

        crate::authority::execute_command(&mut world, Command::SpawnSquadMax { director_id, tier });
        assert!(world.mobs.is_empty());
        assert_eq!(world.directors.points[0], squad.cost, "bulk command checks unlock");

        // The manual command charges the price. The caller UI gates the unlock.
        crate::authority::execute_command(&mut world, Command::SpawnSquad { director_id, tier });
        assert_eq!(world.mobs.len(), squad.count);
        assert_eq!(world.directors.points[0], 0.0);
        assert_eq!(world.directors.squad_cooldowns[0][usize::from(tier - 1)], FIXED_SIM_DT);
    }

    #[test]
    fn director_mask_sees_income_and_expired_cooldown_before_deciding() {
        let model = force_director_preference(1, None);
        let squad = get_squad_config(1);
        let outcomes = [false, true].map(|runtime| {
            let mut world = World::seeded(59, true);
            spawn_tier_altar(&mut world, Vec2::splat(500.0), 1);
            let d = world.directors.row_mut(0);
            *d.points = squad.cost - *d.income_rate - 3.0;
            *d.income_timer = 2.0 - FIXED_SIM_DT;
            d.squad_cooldowns[0] = FIXED_SIM_DT;
            assert_eq!(forecast(&world, &model).target_action, 0);
            let mut decisions = 0;
            step_match(&mut world, None, |world| {
                decisions += 1;
                assert_eq!(world.directors.squad_cooldowns[0][0], 0.0);
                assert_eq!(world.directors.points[0], squad.cost);
                assert_eq!(forecast(world, &model).target_action, 1);
                if runtime {
                    update_director_policy(world, world.game_time, &model);
                } else {
                    run_director_decision(&mut NoPresentation, world, world.game_time, &model, &mut 0, &mut [0; 16]);
                }
            }).unwrap();
            assert_eq!(decisions, 1);
            assert_eq!(world.directors.points[0], 0.0);
            assert_eq!(world.directors.squad_cooldowns[0][0], squad.cooldown);
            assert_eq!(world.directors.total_mobs_spawned[0], squad.count);
            let ids_and_positions = world.mobs.iter().map(|mob| (mob.id, mob.pos)).collect::<Vec<_>>();
            (ids_and_positions, world.simulation_rng_preview())
        });
        assert_eq!(outcomes[0], outcomes[1]);
    }

    #[test]
    fn deterministic_seed_reproducible() {
        let boss = BossModel::default();
        let director = DirectorModel::default();

        let a = run_headless_simulation(
            &boss,
            &director,
            42,
            MatchRules::with_cap_seconds(30.0),
        );
        let b = run_headless_simulation(
            &boss,
            &director,
            42,
            MatchRules::with_cap_seconds(30.0),
        );

        assert_eq!(a.survival_time.to_bits(), b.survival_time.to_bits());
        assert_eq!(
            a.damage_dealt_to_boss.to_bits(),
            b.damage_dealt_to_boss.to_bits()
        );
        assert_eq!(a.boss_level, b.boss_level);
        assert_eq!(
            a.director_points_spent.to_bits(),
            b.director_points_spent.to_bits()
        );
        assert_eq!(a.altars_built, b.altars_built);
        assert_eq!(a.mobs_spawned_by_tier, b.mobs_spawned_by_tier);
    }

    #[test]
    fn test_boss_dash_parity_simulation_and_runtime() {
        use crate::content::structures::spawn_blood_altar;
        use crate::ecs::components::combat::Faction;
        use crate::ecs::world::ProjectileEntity;

        let mut world_sim = World::new();
        world_sim.is_headless = true;
        world_sim.bosses.boss_pos[0] = Vec2::new(500.0, 500.0);
        world_sim.bosses.boss_facing[0] = Vec2::X;

        let mut world_runtime = World::new();
        world_runtime.is_headless = true;
        world_runtime.bosses.boss_pos[0] = Vec2::new(500.0, 500.0);
        world_runtime.bosses.boss_facing[0] = Vec2::X;

        let target_pos = Vec2::new(680.0, 500.0);

        // Алтари
        spawn_blood_altar(&mut world_sim, target_pos);
        spawn_blood_altar(&mut world_runtime, target_pos);
        let altar_initial_hp = world_sim.structures.health[0].current;

        // Снаряды
        world_sim.projectiles.push(ProjectileEntity {
            id: 101,
            pos: target_pos,
            prev_pos: target_pos,
            vel: Vec2::ZERO,
            radius: 8.0,
            damage: 20.0,
            damage_type: crate::ecs::components::combat::DamageType::Physical,
            armor_penetration: 0.0,
            pierce: 1,
            lifetime: 2.0,
            faction: Faction::Director,
            owner_boss_id: None,
            homing_strength: 0.0,
            source_weapon: None,
        });
        world_runtime.projectiles.push(ProjectileEntity {
            id: 102,
            pos: target_pos,
            prev_pos: target_pos,
            vel: Vec2::ZERO,
            radius: 8.0,
            damage: 20.0,
            damage_type: crate::ecs::components::combat::DamageType::Physical,
            armor_penetration: 0.0,
            pierce: 1,
            lifetime: 2.0,
            faction: Faction::Director,
            owner_boss_id: None,
            homing_strength: 0.0,
            source_weapon: None,
        });

        // Выполняем рывок
        crate::ecs::systems::boss_ai::update_player_boss(&mut world_sim, 0, 0.05, Vec2::ZERO, Vec2::X, true);
        crate::ecs::systems::boss_ai::resolve_boss_dash(&mut world_runtime, 0, Vec2::X);

        // Сверяем идентичность
        assert_eq!(world_sim.bosses.boss_pos[0], world_runtime.bosses.boss_pos[0]);
        assert_eq!(world_sim.bosses.boss_facing[0], world_runtime.bosses.boss_facing[0]);
        assert_eq!(world_sim.bosses.boss_vel[0], world_runtime.bosses.boss_vel[0]);
        assert_eq!(world_sim.structures.health[0].current, world_runtime.structures.health[0].current);
        assert_eq!(world_sim.structures.health[0].current, altar_initial_hp - 160.0);
        assert_eq!(world_sim.projectiles.lifetime[0], 0.0);
        assert_eq!(world_runtime.projectiles.lifetime[0], 0.0);
    }

    #[test]
    fn test_simulation_collecting_frames() {
        let boss = BossModel::default();
        let director = DirectorModel::default();
        let (_result, frames) = run_headless_simulation_collecting_frames(
            &boss,
            &director,
            42,
            MatchRules::with_cap_seconds(2.0),
            1,
        );
        assert!(!frames.is_empty(), "Frames should not be empty");
        for frame in &frames {
            for &[cx, cy] in frame {
                assert!(cx < 207, "cx out of bounds: {}", cx);
                assert!(cy < 139, "cy out of bounds: {}", cy);
            }
        }
    }

    fn compute_match_digest(res: &MatchResult) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        const FNV_PRIME: u64 = 0x100000001b3;
        let mut feed_bytes = |bytes: &[u8]| {
            for &b in bytes {
                hash ^= b as u64;
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        };
        let norm_f32 = |v: f32| -> [u8; 4] {
            if v == 0.0 { 0.0f32.to_bits().to_le_bytes() } else { v.to_bits().to_le_bytes() }
        };

        feed_bytes(&res.seed.to_le_bytes());
        feed_bytes(&norm_f32(res.match_cap));
        feed_bytes(&norm_f32(res.survival_time));
        feed_bytes(&(res.boss_level as u32).to_le_bytes());
        feed_bytes(&[res.boss_won as u8]);
        feed_bytes(&norm_f32(res.damage_dealt_to_boss));
        feed_bytes(&norm_f32(res.director_points_spent));
        feed_bytes(&(res.altars_built as u64).to_le_bytes());
        feed_bytes(&(res.altars_destroyed as u64).to_le_bytes());
        feed_bytes(&(res.obelisks_deactivated as u64).to_le_bytes());
        for &c in &res.mobs_spawned_by_tier {
            feed_bytes(&(c as u64).to_le_bytes());
        }
        hash
    }

    #[test]
    fn test_control_simulation_digest_stable() {
        let build_models = || {
            rand::seed(0xC0FFEE_437_u64);
            (BossModel::default(), DirectorModel::default())
        };
        let (boss_a, dir_a) = build_models();
        let (boss_b, dir_b) = build_models();

        let rules = MatchRules::with_cap_seconds(15.0);
        let res_a = run_headless_simulation(&boss_a, &dir_a, 1337, rules);
        let res_b = run_headless_simulation(&boss_b, &dir_b, 1337, rules);

        let d_a = compute_match_digest(&res_a);
        let d_b = compute_match_digest(&res_b);
        assert_eq!(d_a, d_b, "Control match digest must be deterministic");
        assert!(res_a.survival_time > 0.0 && res_a.survival_time.is_finite());
        // Единый порядок фаз 20 Гц и порядок контактов снаряда по времени и ID.
        const EXPECTED_CONTROL_MATCH_DIGEST: u64 = 0x811521137436bf79;
        assert_eq!(
            d_a,
            EXPECTED_CONTROL_MATCH_DIGEST,
            "Control simulation digest drifted: got {:#018x}, expected {:#018x}",
            d_a,
            EXPECTED_CONTROL_MATCH_DIGEST
        );
    }

    #[test]
    fn match_digests_match_across_worker_counts() {
        use rayon::prelude::*;

        rand::seed(100_260);
        let boss = BossModel::default();
        let director = DirectorModel::default();
        let replay = |threads| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                [17, 88, 201, 492].into_par_iter().map(|seed| {
                    compute_match_digest(&run_headless_simulation_with_boss_count(
                        &boss, &director, seed, MatchRules::with_cap_seconds(15.0), 4,
                    ))
                }).collect::<Vec<_>>()
            })
        };
        assert_eq!(replay(1), replay(4));
    }

    // Post stand-off movement baseline for unchanged fitness rules v12 on x64 MSVC. Per-tick f32 fingerprints are platform-specific.
    #[cfg(all(target_os = "windows", target_env = "msvc", target_arch = "x86_64"))]
    #[test]
    fn coop_digest_oracle_for_fitness_v12() {
        rand::seed(100_260);
        let boss = BossModel::default();
        let director = DirectorModel::default();
        let rules = MatchRules::with_cap_seconds(45.0);
        let scenarios = [
            (1, 88, 45.0, 0xc232d4d00b651420, 0x82fe0cccd19dcfca),
            (1, 492, 45.0, 0x142d9b6b204f2c68, 0xb0ab0fc2e179baea),
            (2, 88, 45.0, 0x15c714b58a34f165, 0xb5fea1130a905b75),
            (2, 492, 45.0, 0xd99a35d47aee8409, 0xe0dcfef06261b407),
            (4, 88, 45.0, 0x8c0d259ccc844b6c, 0xee5d73a6740db0fd),
            (4, 492, 45.0, 0xf1e3a2e91f5e92d5, 0x5f7bf410f48bc220),
            (8, 88, 45.0, 0x1467c0958c92fa52, 0x29828a1aed798bf4),
            (8, 492, 45.0, 0xa69c7a0029afd006, 0x33123ef118208b12),
        ];

        let mut observed = Vec::with_capacity(scenarios.len());
        for (count, seed, seconds, _, _) in scenarios {
            let mut trace = 0xcbf29ce484222325_u64;
            let mut record = |word: u32| {
                for byte in word.to_le_bytes() {
                    trace = (trace ^ u64::from(byte)).wrapping_mul(0x100000001b3);
                }
            };
            let result = run_headless_simulation_with_frame_recorder(
                &boss, &director, seed, rules, count, |world| {
                    record(world.simulation_tick);
                    record(world.simulation_rng_preview());
                    for player in world.bosses.iter() {
                        for word in [
                            u32::from(player.id),
                            player.boss_pos.x.to_bits(),
                            player.boss_pos.y.to_bits(),
                            player.boss_health.current.to_bits(),
                            player.boss_invulnerable_timer.to_bits(),
                            player.boss_dash_cooldown.to_bits(),
                            player.boss_still_time.to_bits(),
                            player.boss_inventory.level,
                            player.boss_inventory.current_xp.to_bits(),
                        ] {
                            record(word);
                        }
                    }
                },
            );
            assert_eq!(result.survival_time, seconds, "{count} Bosses, seed {seed}");
            observed.push((count, seed, result.survival_time, compute_match_digest(&result), trace));
        }
        assert_eq!(observed, scenarios, "co-op matrix changed, observed: {observed:x?}");
    }

    #[test]
    fn test_simulation_sets_match_duration_and_exact_tick_count() {
        let boss = BossModel::default();
        let director = DirectorModel::default();
        let mut observed_duration = None;
        let mut ticks = 0usize;
        let res = run_headless_simulation_with_frame_recorder(
            &boss,
            &director,
            7,
            MatchRules::with_cap_seconds(120.0),
            1,
            |world| {
                observed_duration = Some(world.match_rules.cap_seconds());
                ticks += 1;
            },
        );
        assert_eq!(observed_duration, Some(120.0));
        assert!(ticks <= 2400);
        if res.boss_won {
            assert_eq!(ticks, 2400);
            assert_eq!(res.survival_time, 120.0);
        }
    }
}
