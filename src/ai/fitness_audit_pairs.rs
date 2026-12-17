//! Counterfactual terminal results and small gameplay probes for the v12 fitness audit.

use glam::vec2;
use serde::Serialize;

use super::simulation::MatchResult;
use super::trainer::{DirectorFitnessBreakdown, director_fitness_breakdown};
use crate::content::structures::{
    ALTAR_BASE_COOLDOWN_SECONDS, spawn_blood_altar, spawn_corner_obelisks, spawn_wall,
};
use crate::ecs::components::combat::{DamageType, Health};
use crate::ecs::components::inventory::DamageSourceKind;
use crate::ecs::systems::director::update_director;
use crate::ecs::world::{PRIMARY_BOSS_ID, World};

#[derive(Serialize)]
pub(crate) struct FitnessPair {
    pub(crate) name: &'static str,
    pub(crate) control: FitnessSide,
    pub(crate) variant: FitnessSide,
    pub(crate) director_utility_delta: f32,
    pub(crate) boss_fitness_delta: f32,
}

#[derive(Serialize)]
pub(crate) struct FitnessSide {
    pub(crate) case_kind: &'static str,
    pub(crate) seed: u64,
    pub(crate) boss_won: bool,
    pub(crate) survival_secs: f32,
    pub(crate) cap_secs: f32,
    pub(crate) living_bosses: usize,
    pub(crate) total_bosses: usize,
    pub(crate) boss_max_hp: f32,
    pub(crate) final_boss_hp: f32,
    pub(crate) actual_boss_hp_healed: f32,
    pub(crate) gross_boss_hp_removed: f32,
    pub(crate) points_spent: f32,
    pub(crate) points_unspent: f32,
    pub(crate) observed_altar_income: f32,
    pub(crate) altars_built: usize,
    pub(crate) altar_uptime_seconds: f32,
    pub(crate) altars_destroyed: usize,
    pub(crate) obelisks_deactivated: usize,
    pub(crate) director: DirectorFitnessBreakdown,
    pub(crate) boss_fitness: f32,
}

#[derive(Clone, Copy)]
struct DamageProbe {
    final_hp: f32,
    healed: f32,
    removed: f32,
}

fn damage_probe(first_hit: f32, heal: f32, second_hit: f32) -> DamageProbe {
    let mut world = World::seeded(88, true);
    world.bosses.boss_health[0] = Health::new(1000.0);
    world.total_damage_dealt_to_boss += world.bosses.row_mut(0).apply_damage(
        first_hit, DamageType::True, DamageSourceKind::Ranged,
    );
    let hp_before_heal = world.bosses.boss_health[0].current;
    world.heal_boss_by_id(PRIMARY_BOSS_ID, heal);
    let healed = world.bosses.boss_health[0].current - hp_before_heal;
    world.total_damage_dealt_to_boss += world.bosses.row_mut(0).apply_damage(
        second_hit, DamageType::True, DamageSourceKind::Ranged,
    );
    let removed = world.total_damage_dealt_to_boss;
    debug_assert_eq!(removed, world.bosses.boss_inventory[0].damage_stats.ranged_total);
    DamageProbe { final_hp: world.bosses.boss_health[0].current, healed, removed }
}

fn with_altar_income_probe(live_altar: bool) -> f32 {
    let mut world = World::seeded(88, true);
    spawn_corner_obelisks(&mut world);
    spawn_wall(&mut world, vec2(800.0, 800.0));
    spawn_blood_altar(&mut world, vec2(1000.0, 1000.0));
    if !live_altar {
        world.structures.last_mut().unwrap().health.current = 0.0;
    }
    // Start both ledgers after spending 500 from the same 1000-point budget.
    world.directors.points[0] = 1000.0;
    assert!(world.directors.row_mut(0).spend_points(500.0));
    for _ in 0..20 {
        update_director(&mut world, 2.0);
    }
    world.directors.points[0]
}

fn reward_fixture(damage: DamageProbe) -> MatchResult {
    MatchResult {
        survival_time: 120.0,
        boss_level: 1,
        boss_won: true,
        damage_dealt_to_boss: damage.removed,
        boss_max_health: 1000.0,
        altars_built: 1,
        altars_destroyed: 0,
        obelisks_deactivated: 0,
        total_altar_uptime_seconds: 30.0,
        director_points_spent: 0.0,
        director_points_unspent: 1000.0,
        mobs_spawned_by_tier: [0; 16],
        director_grades: (0, 0, 0),
        total_meditation_time: 0.0,
        distance_walked: 0.0,
        boss_dashes: 0,
        boss_damage_stats: Default::default(),
        final_weapons: Vec::new(),
        final_passives: Vec::new(),
        living_bosses: 1,
        total_bosses: 1,
        match_cap: 120.0,
        seed: 88,
    }
}

fn summary(result: &MatchResult, damage: DamageProbe, observed_altar_income: f32) -> FitnessSide {
    let director = director_fitness_breakdown(result);
    FitnessSide {
        case_kind: "terminal_counterfactual",
        seed: result.seed,
        boss_won: result.boss_won,
        survival_secs: result.survival_time,
        cap_secs: result.match_cap,
        living_bosses: result.living_bosses,
        total_bosses: result.total_bosses,
        boss_max_hp: result.boss_max_health,
        final_boss_hp: damage.final_hp,
        actual_boss_hp_healed: damage.healed,
        gross_boss_hp_removed: result.damage_dealt_to_boss,
        points_spent: result.director_points_spent,
        points_unspent: result.director_points_unspent,
        observed_altar_income,
        altars_built: result.altars_built,
        altar_uptime_seconds: result.total_altar_uptime_seconds,
        altars_destroyed: result.altars_destroyed,
        obelisks_deactivated: result.obelisks_deactivated,
        director,
        boss_fitness: -director.utility,
    }
}

fn pair(name: &'static str, control: FitnessSide, variant: FitnessSide) -> FitnessPair {
    let director_utility_delta = variant.director.utility - control.director.utility;
    let boss_fitness_delta = variant.boss_fitness - control.boss_fitness;
    FitnessPair { name, control, variant, director_utility_delta, boss_fitness_delta }
}

/// Hold winner, survivors and cap fixed. One-factor pairs also hold elapsed
/// duration fixed. The coupled time/altar counterfactual is explicitly labeled.
pub(crate) fn paired_fitness_scenarios() -> Vec<FitnessPair> {
    let hit = damage_probe(200.0, 0.0, 0.0);
    let healed = damage_probe(200.0, 150.0, 0.0);
    let hit_again = damage_probe(200.0, 150.0, 150.0);
    let harder_hit = damage_probe(600.0, 0.0, 0.0);
    let capped_hit = damage_probe(700.0, 400.0, 300.0);
    let above_cap_hit = damage_probe(700.0, 800.0, 700.0);
    let base = reward_fixture(hit);
    let control = || summary(&base, hit, 0.0);

    let spend = MatchResult {
        director_points_spent: 500.0, director_points_unspent: 500.0, ..base.clone()
    };
    let uptime = MatchResult { total_altar_uptime_seconds: 90.0, ..base.clone() };
    let built = MatchResult { altars_built: 3, ..base.clone() };
    let dead_altar_unspent = with_altar_income_probe(false);
    let live_altar_unspent = with_altar_income_probe(true);
    let income_control = MatchResult {
        director_points_spent: 500.0, director_points_unspent: dead_altar_unspent, ..base.clone()
    };
    let income_bonus = MatchResult {
        director_points_unspent: live_altar_unspent, ..income_control.clone()
    };
    let destroyed = MatchResult { altars_destroyed: 1, ..base.clone() };
    let deactivated = MatchResult { obelisks_deactivated: 1, ..base.clone() };
    let cooldown = ALTAR_BASE_COOLDOWN_SECONDS;
    let normalized_uptime = base.survival_time * (base.survival_time / cooldown + 1.0) * 0.5;
    let uptime_at_cap = MatchResult { total_altar_uptime_seconds: normalized_uptime, ..base.clone() };
    let uptime_above_cap = MatchResult { total_altar_uptime_seconds: 2.0 * normalized_uptime, ..base.clone() };
    let structures_at_cap = MatchResult {
        altars_built: 20, altars_destroyed: 12, obelisks_deactivated: 4, ..base.clone()
    };
    let structures_above_cap = MatchResult {
        altars_destroyed: 13, obelisks_deactivated: 5, ..structures_at_cap.clone()
    };
    let wipe = damage_probe(1000.0, 0.0, 0.0);
    let early_win = MatchResult {
        match_cap: 300.0,
        survival_time: 1.0,
        boss_won: false,
        living_bosses: 0,
        total_altar_uptime_seconds: 1.0,
        ..reward_fixture(wipe)
    };
    let later_win = MatchResult {
        survival_time: 13.0, total_altar_uptime_seconds: 13.0, ..early_win.clone()
    };

    vec![
        pair("spend_more_at_same_total_budget", control(), summary(&spend, hit, 0.0)),
        pair("heal_without_more_removed_hp", control(), summary(&reward_fixture(healed), healed, 0.0)),
        pair("repeat_hit_after_heal_at_same_final_hp", control(), summary(&reward_fixture(hit_again), hit_again, 0.0)),
        pair("more_removed_hp_at_same_survival", control(), summary(&reward_fixture(harder_hit), harder_hit, 0.0)),
        pair("more_altar_uptime_at_same_altars_built", control(), summary(&uptime, hit, 0.0)),
        pair("more_altars_built_at_same_uptime", control(), summary(&built, hit, 0.0)),
        pair(
            "unspent_altar_income_at_same_scored_uptime",
            summary(&income_control, hit, 0.0),
            summary(&income_bonus, hit, live_altar_unspent - dead_altar_unspent),
        ),
        pair("destroy_one_altar_at_same_uptime", control(), summary(&destroyed, hit, 0.0)),
        pair("deactivate_one_obelisk", control(), summary(&deactivated, hit, 0.0)),
        pair(
            "removed_hp_above_damage_cap",
            summary(&reward_fixture(capped_hit), capped_hit, 0.0),
            summary(&reward_fixture(above_cap_hit), above_cap_hit, 0.0),
        ),
        pair(
            "altar_uptime_above_cap",
            summary(&uptime_at_cap, hit, 0.0), summary(&uptime_above_cap, hit, 0.0),
        ),
        pair(
            "structure_counts_above_caps",
            summary(&structures_at_cap, hit, 0.0), summary(&structures_above_cap, hit, 0.0),
        ),
        pair(
            "later_early_director_win_with_live_starting_altar",
            summary(&early_win, wipe, 0.0), summary(&later_win, wipe, 0.0),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::models::{BossModel, DirectorModel};
    use crate::ai::simulation::run_headless_simulation_with_frame_recorder;
    use crate::ai::trainer::director_utility;
    use crate::content::structures::{STRUCTURE_OBELISK, is_altar_structure_type};
    use crate::core::random::{Pcg32, with_game_rng};
    use crate::core::time::{FIXED_SIM_DT, MatchRules};

    #[test]
    fn fitness_audit_pairs_isolate_scoring_pathways() {
        let pairs = paired_fitness_scenarios();
        let expected = [
            22.727_272,
            0.0,
            30.0,
            80.0,
            15.671_642,
            0.0,
            50.0 * (500.0 / 1520.0 - 500.0 / 1460.0),
            -8.0,
            -25.0,
            0.0,
            0.0,
            0.0,
            104.571_43,
        ];
        assert_eq!(pairs.len(), expected.len());
        for (pair, expected_delta) in pairs.iter().zip(expected) {
            let control = &pair.control;
            let variant = &pair.variant;
            assert_eq!(control.boss_won, variant.boss_won, "{}", pair.name);
            assert_eq!(control.living_bosses, variant.living_bosses);
            assert_eq!(control.total_bosses, variant.total_bosses);
            assert_eq!(control.cap_secs, variant.cap_secs);
            if pair.name == "later_early_director_win_with_live_starting_altar" {
                assert!((variant.director.time_reward - control.director.time_reward + 24.0).abs() < 1e-4);
                assert!((variant.director.altar_reward - control.director.altar_reward - 128.571_43).abs() < 1e-4);
            } else {
                assert_eq!(control.survival_secs, variant.survival_secs);
            }
            assert!(
                (pair.director_utility_delta - expected_delta).abs() < 1e-4,
                "{}: got {}, expected {expected_delta}",
                pair.name, pair.director_utility_delta,
            );
            assert_eq!(pair.director_utility_delta, -pair.boss_fitness_delta);
        }
        assert_eq!(pairs[1].variant.final_boss_hp, 950.0);
        assert_eq!(pairs[2].control.final_boss_hp, pairs[2].variant.final_boss_hp);
        assert_eq!(pairs[2].variant.actual_boss_hp_healed, 150.0);
        assert_eq!(pairs[2].variant.gross_boss_hp_removed, 350.0);
        assert_eq!(pairs[6].variant.observed_altar_income, 60.0);
        assert_eq!(pairs[10].control.director.altar_reward, 150.0);
        assert_eq!(pairs[10].variant.director.altar_reward, 150.0);
    }

    #[test]
    fn fitness_audit_gameplay_probes_track_applied_hp_and_live_altars() {
        let probe = damage_probe(700.0, 800.0, 1200.0);
        assert_eq!(probe.final_hp, 0.0);
        assert_eq!(probe.healed, 700.0);
        assert_eq!(probe.removed, 1700.0, "exclude overkill and count re-damaged healed HP");
        assert_eq!(with_altar_income_probe(false), 860.0);
        assert_eq!(with_altar_income_probe(true), 920.0);

        let ((boss, mut director), _) = with_game_rng(Pcg32::new(88), || {
            (BossModel::default(), DirectorModel::default())
        });
        director.neural_net = None;
        director.squad_spawn_weights.fill(0.0);
        director.altar_build_priority = 0.0;
        let mut uptime = 0.0;
        let result = run_headless_simulation_with_frame_recorder(
            &boss, &director, 88, MatchRules::with_cap_seconds(0.5), 1, |world| {
                assert_eq!(world.structures.iter().filter(|s| {
                    s.structure_type == STRUCTURE_OBELISK && s.health.is_alive()
                }).count(), 4);
                assert_eq!(world.structures.iter().filter(|s| {
                    is_altar_structure_type(s.structure_type) && s.health.is_alive()
                }).count(), 1);
                uptime += FIXED_SIM_DT;
            },
        );
        assert_eq!(result.altars_built, 1, "initial free altar is included");
        assert_eq!(result.director_points_spent, 0.0);
        assert_eq!(result.total_altar_uptime_seconds.to_bits(), uptime.to_bits());
    }

    #[test]
    fn fitness_audit_elimination_bonus_reads_final_roster() {
        let hit = damage_probe(200.0, 0.0, 0.0);
        let mut result = MatchResult { total_bosses: 8, living_bosses: 8, ..reward_fixture(hit) };
        assert_eq!(director_fitness_breakdown(&result).kill_bonus, 0.0);
        result.living_bosses = 1;
        assert!(result.boss_won);
        assert_eq!(director_fitness_breakdown(&result).kill_bonus, 350.0);
        result.living_bosses = 0;
        result.boss_won = false;
        assert_eq!(director_fitness_breakdown(&result).kill_bonus, 400.0);
        result.total_bosses = 0;
        assert_eq!(director_fitness_breakdown(&result).kill_bonus, 400.0);
        result.boss_won = true;
        assert_eq!(director_fitness_breakdown(&result).kill_bonus, 0.0);
    }

    // Original scoring expression from c8aef10, preserving its exact f32 grouping.
    fn legacy_director_utility(res: &MatchResult) -> f32 {
        let cap = res.match_cap.max(1.0);
        let survival_frac = (res.survival_time / cap).clamp(0.0, 1.0);
        let time_reward = (1.0 - survival_frac) * 600.0;
        let kill_fraction = if res.total_bosses > 0 {
            res.total_bosses.saturating_sub(res.living_bosses) as f32 / res.total_bosses as f32
        } else if res.boss_won {
            0.0
        } else {
            1.0
        };
        let kill_bonus = kill_fraction * 400.0;
        let damage_frac = (res.damage_dealt_to_boss / res.boss_max_health.max(1.0)).clamp(0.0, 1.0);
        let damage_reward = damage_frac * 200.0;
        let altar_cooldown = ALTAR_BASE_COOLDOWN_SECONDS;
        let altar_intervals = (res.survival_time / altar_cooldown).max(1.0);
        let expected_max_uptime = (res.survival_time * (altar_intervals + 1.0) * 0.5).max(altar_cooldown);
        let uptime_frac = (res.total_altar_uptime_seconds / expected_max_uptime).clamp(0.0, 1.0);
        let altar_reward = uptime_frac * 150.0;
        let economy_denom = res.director_points_spent + res.director_points_unspent + 100.0;
        let economy_reward = (res.director_points_spent / economy_denom).clamp(0.0, 1.0) * 50.0;
        let boss_structure_reward = res.altars_destroyed.min(12) as f32 * 8.0
            + res.obelisks_deactivated.min(4) as f32 * 25.0;
        (time_reward + kill_bonus + damage_reward + altar_reward + economy_reward - boss_structure_reward)
            .clamp(-1400.0, 1400.0)
    }

    #[test]
    fn fitness_audit_decomposition_matches_legacy_f32_bits() {
        let mut rng = fastrand::Rng::with_seed(0xF17E_5512);
        let mut result = reward_fixture(damage_probe(0.0, 0.0, 0.0));
        for index in 0..4096 {
            result.match_cap = if index % 17 == 0 { 0.5 } else { 300.0 * rng.f32() };
            result.survival_time = result.match_cap * 1.2 * rng.f32();
            result.total_bosses = rng.usize(0..=8);
            result.living_bosses = rng.usize(0..=result.total_bosses);
            result.boss_won = if result.total_bosses == 0 { rng.bool() } else { result.living_bosses > 0 };
            result.boss_max_health = 6000.0 * rng.f32();
            result.damage_dealt_to_boss = result.boss_max_health * 2.0 * rng.f32();
            result.total_altar_uptime_seconds = 20.0 * result.survival_time * rng.f32();
            result.director_points_spent = 125_000.0 * rng.f32();
            result.director_points_unspent = 1000.0 * rng.f32();
            result.altars_destroyed = rng.usize(0..=16);
            result.obelisks_deactivated = rng.usize(0..=6);
            let prior = legacy_director_utility(&result);
            assert_eq!(director_fitness_breakdown(&result).utility.to_bits(), prior.to_bits(), "case {index}");
            assert_eq!(director_utility(&result).to_bits(), prior.to_bits(), "case {index}");
        }
    }
}
