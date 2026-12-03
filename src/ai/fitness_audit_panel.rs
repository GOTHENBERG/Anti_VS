use std::io;
use std::path::Path;

use rayon::prelude::*;
use serde::Serialize;

use super::league::ControlLeagueRoster;
use super::models::{BossModel, DirectorModel, FITNESS_RULES_VERSION, MODEL_FORMAT_VERSION};
use super::sensors::SENSOR_SCHEMA_VERSION;
use super::simulation::run_headless_simulation_with_frame_recorder;
use super::trainer::{DirectorFitnessBreakdown, director_fitness_breakdown};
use crate::core::random::{Pcg32, with_game_rng};
use crate::core::time::MatchRules;
use crate::ecs::systems::tick::match_finished;
use crate::ecs::world::PlayerId;

const INITIAL_BOSS_SEED: u64 = 0xA08F_175C;
const FALLBACK_DIRECTOR_SEED: u64 = 0xA08F_175D;
const OPPONENT_ROSTER_SEED: u64 = 0xA08F_175E;
const OPPONENT_MUTATION_RATE: f32 = 0.18;
const OPPONENT_MUTATION_SIGMA: f32 = 0.12;
const GAME_SEED: u64 = 0xA08F_2026_0000;

// Lock the panel before evaluating the policies. Both short solo cases have
// the same rules and different seeds. The others vary duration or team size.
const CASE_SPECS: [(&str, usize, u32); 6] = [
    ("solo_300", 1, 300),
    ("solo_300", 1, 300),
    ("solo_600", 1, 600),
    ("coop4_240", 4, 240),
    ("coop8_180", 8, 180),
    ("coop8_240", 8, 240),
];

#[derive(Clone, Copy, Serialize)]
struct Case {
    index: usize,
    scenario: &'static str,
    opponent: &'static str,
    opponent_index: usize,
    seed: u64,
    boss_count: usize,
    match_cap_seconds: u32,
}

struct Opponent {
    id: &'static str,
    origin: &'static str,
    mutation_seed: Option<u64>,
    director: DirectorModel,
}

#[derive(Serialize)]
struct OpponentReport {
    id: &'static str,
    origin: &'static str,
    mutation_seed: Option<u64>,
    effective_model_hash: String,
}

fn build_opponents() -> Vec<Opponent> {
    let (league, _) = with_game_rng(Pcg32::new(OPPONENT_ROSTER_SEED), ControlLeagueRoster::holdout);
    let mut opponents: Vec<_> = league.boss_opponents.into_iter().enumerate().map(|(index, (id, mut director))| {
        let seed = OPPONENT_ROSTER_SEED + index as u64;
        with_game_rng(Pcg32::new(seed), || {
            director.neural_net.as_mut().expect("neural control opponent")
                .mutate(OPPONENT_MUTATION_RATE, OPPONENT_MUTATION_SIGMA);
        });
        Opponent {
            id,
            origin: "control-league-v2-holdout with a fixed additional mutation",
            mutation_seed: Some(seed),
            director,
        }
    }).collect();
    let (mut director, _) = with_game_rng(Pcg32::new(FALLBACK_DIRECTOR_SEED), DirectorModel::default);
    director.version = "fitness-audit-fallback-siege".into();
    director.neural_net = None;
    director.total_synapses = 0;
    director.altar_build_priority = 1.0;
    director.squad_spawn_weights = vec![
        3.0, 1.0, 4.0, 1.0, 1.0, 1.0, 4.0, 2.0,
        1.0, 1.0, 3.0, 1.0, 1.0, 1.0, 2.0, 2.0,
    ];
    opponents.push(Opponent {
        id: "dir_fallback_siege",
        origin: "fixed altar-and-ranged-spawn weights",
        mutation_seed: None,
        director,
    });
    opponents
}

fn build_cases(opponents: &[Opponent]) -> Vec<Case> {
    opponents.iter().enumerate().flat_map(|(opponent_index, opponent)| {
        CASE_SPECS.into_iter().enumerate().map(move |(offset, (scenario, boss_count, match_cap_seconds))| {
            Case {
                index: opponent_index * CASE_SPECS.len() + offset,
                scenario,
                opponent: opponent.id,
                opponent_index,
                seed: GAME_SEED + (opponent_index as u64) * 256 + offset as u64,
                boss_count,
                match_cap_seconds,
            }
        })
    }).collect()
}

fn effective_hash(model: &impl Serialize) -> Result<String, serde_json::Error> {
    Ok(super::content_hash_hex(&serde_json::to_vec(model)?))
}

#[derive(Serialize)]
struct BossAtEnd {
    player_id: PlayerId,
    level: u32,
    alive: bool,
    residual_xp: f32,
    xp_required: f32,
}

#[derive(Serialize)]
struct Evaluation {
    case_index: usize,
    boss_fitness: f64,
    director_fitness: DirectorFitnessBreakdown,
    boss_won: bool,
    survival_seconds: f32,
    damage_to_bosses: f32,
    director_points_spent: f32,
    altars_built: usize,
    mobs_spawned_by_tier: [usize; 16],
    altars_destroyed: usize,
    obelisks_deactivated: usize,
    living_bosses: usize,
    mean_final_level: f64,
    mean_residual_xp: f64,
    mean_xp_fraction: f64,
    final_bosses: Vec<BossAtEnd>,
}

fn evaluate(case: Case, boss: &BossModel, opponent: &DirectorModel) -> Evaluation {
    let mut final_bosses: Vec<BossAtEnd> = Vec::new();
    let result = run_headless_simulation_with_frame_recorder(
        boss, opponent, case.seed,
        MatchRules::with_cap_seconds(case.match_cap_seconds as f32),
        case.boss_count,
        |world| {
            if match_finished(world) {
                final_bosses.extend(world.bosses.iter().map(|boss| BossAtEnd {
                    player_id: boss.id,
                    level: boss.boss_inventory.level,
                    alive: boss.boss_health.is_alive(),
                    residual_xp: boss.boss_inventory.current_xp,
                    xp_required: boss.boss_inventory.xp_to_next_level,
                }));
            }
        },
    );
    assert_eq!(final_bosses.len(), case.boss_count);
    let average = |read: fn(&BossAtEnd) -> f64| {
        final_bosses.iter().map(read).sum::<f64>() / final_bosses.len() as f64
    };
    let director_fitness = director_fitness_breakdown(&result);
    Evaluation {
        case_index: case.index,
        boss_fitness: -f64::from(director_fitness.utility),
        director_fitness,
        boss_won: result.boss_won,
        survival_seconds: result.survival_time,
        damage_to_bosses: result.damage_dealt_to_boss,
        director_points_spent: result.director_points_spent,
        altars_built: result.altars_built,
        mobs_spawned_by_tier: result.mobs_spawned_by_tier,
        altars_destroyed: result.altars_destroyed,
        obelisks_deactivated: result.obelisks_deactivated,
        living_bosses: result.living_bosses,
        mean_final_level: average(|row| f64::from(row.level)),
        mean_residual_xp: average(|row| f64::from(row.residual_xp)),
        mean_xp_fraction: average(|row| f64::from(row.residual_xp / row.xp_required.max(1.0))),
        final_bosses,
    }
}

struct Scope {
    id: &'static str,
    indices: Vec<usize>,
}

fn scopes(cases: &[Case], get_id: impl Fn(&Case) -> &'static str) -> Vec<Scope> {
    let mut output: Vec<Scope> = Vec::new();
    for case in cases {
        let id = get_id(case);
        if let Some(scope) = output.iter_mut().find(|scope| scope.id == id) {
            scope.indices.push(case.index);
        } else {
            output.push(Scope { id, indices: vec![case.index] });
        }
    }
    output
}

#[derive(Serialize)]
struct NamedSummary<T> {
    id: &'static str,
    metrics: T,
}

fn summarize_scopes<T>(scopes: &[Scope], summarize: impl Fn(&[usize]) -> T) -> Vec<NamedSummary<T>> {
    scopes.iter().map(|scope| NamedSummary {
        id: scope.id,
        metrics: summarize(&scope.indices),
    }).collect()
}

#[derive(Serialize)]
struct Metrics {
    matches: usize,
    wins: usize,
    win_rate: f64,
    mean_boss_fitness: f64,
    mean_survival_seconds: f64,
    mean_damage_to_bosses: f64,
    mean_final_level: f64,
    mean_residual_xp: f64,
    mean_xp_fraction: f64,
    mean_altars_built: f64,
    mean_director_points_spent: f64,
    mean_altars_destroyed: f64,
    mean_obelisks_deactivated: f64,
    worst_matches: Vec<usize>,
}

fn metrics(rows: &[Evaluation], indices: &[usize]) -> Metrics {
    let n = indices.len() as f64;
    let average = |read: fn(&Evaluation) -> f64| {
        indices.iter().map(|&i| read(&rows[i])).sum::<f64>() / n
    };
    let wins = indices.iter().filter(|&&i| rows[i].boss_won).count();
    let mut worst_matches = indices.to_vec();
    worst_matches.sort_by(|&a, &b| rows[a].boss_fitness.total_cmp(&rows[b].boss_fitness));
    worst_matches.truncate(3);
    Metrics {
        matches: indices.len(),
        wins,
        win_rate: wins as f64 / n,
        mean_boss_fitness: average(|row| row.boss_fitness),
        mean_survival_seconds: average(|row| f64::from(row.survival_seconds)),
        mean_damage_to_bosses: average(|row| f64::from(row.damage_to_bosses)),
        mean_final_level: average(|row| row.mean_final_level),
        mean_residual_xp: average(|row| row.mean_residual_xp),
        mean_xp_fraction: average(|row| row.mean_xp_fraction),
        mean_altars_built: average(|row| row.altars_built as f64),
        mean_director_points_spent: average(|row| f64::from(row.director_points_spent)),
        mean_altars_destroyed: average(|row| row.altars_destroyed as f64),
        mean_obelisks_deactivated: average(|row| row.obelisks_deactivated as f64),
        worst_matches,
    }
}

#[derive(Serialize)]
struct PolicyReport {
    id: &'static str,
    origin: String,
    generation: u32,
    model_version: u32,
    stored_fitness_version: u32,
    effective_model_hash: String,
    aggregate: Metrics,
    by_opponent: Vec<NamedSummary<Metrics>>,
    by_scenario: Vec<NamedSummary<Metrics>>,
    matches: Vec<Evaluation>,
}

#[derive(Serialize)]
struct PairedMetrics {
    matches: usize,
    reference_wins: usize,
    active_wins: usize,
    flips_to_win: usize,
    flips_to_loss: usize,
    mean_boss_fitness_delta: f64,
    worst_boss_fitness_delta: f64,
    mean_survival_seconds_delta: f64,
    mean_damage_to_bosses_delta: f64,
    mean_final_level_delta: f64,
    mean_residual_xp_delta: f64,
    worst_matches: Vec<usize>,
}

fn paired_metrics(reference: &[Evaluation], active: &[Evaluation], indices: &[usize]) -> PairedMetrics {
    let pairs = || indices.iter().map(|&i| (&reference[i], &active[i]));
    let average_delta = |read: fn(&Evaluation) -> f64| {
        pairs().map(|(old, current)| read(current) - read(old)).sum::<f64>() / indices.len() as f64
    };
    let fitness_delta = |i: usize| active[i].boss_fitness - reference[i].boss_fitness;
    let mut worst_matches = indices.to_vec();
    worst_matches.sort_by(|&a, &b| fitness_delta(a).total_cmp(&fitness_delta(b)));
    worst_matches.truncate(3);
    PairedMetrics {
        matches: indices.len(),
        reference_wins: pairs().filter(|(old, _)| old.boss_won).count(),
        active_wins: pairs().filter(|(_, current)| current.boss_won).count(),
        flips_to_win: pairs().filter(|(old, current)| !old.boss_won && current.boss_won).count(),
        flips_to_loss: pairs().filter(|(old, current)| old.boss_won && !current.boss_won).count(),
        mean_boss_fitness_delta: average_delta(|row| row.boss_fitness),
        worst_boss_fitness_delta: fitness_delta(worst_matches[0]),
        mean_survival_seconds_delta: average_delta(|row| f64::from(row.survival_seconds)),
        mean_damage_to_bosses_delta: average_delta(|row| f64::from(row.damage_to_bosses)),
        mean_final_level_delta: average_delta(|row| row.mean_final_level),
        mean_residual_xp_delta: average_delta(|row| row.mean_residual_xp),
        worst_matches,
    }
}

#[derive(Serialize)]
struct Comparison {
    reference: &'static str,
    candidate: &'static str,
    aggregate: PairedMetrics,
    by_opponent: Vec<NamedSummary<PairedMetrics>>,
    by_scenario: Vec<NamedSummary<PairedMetrics>>,
}

#[derive(Serialize)]
pub(super) struct BossProgressReport {
    fitness_rules_version: u32,
    model_format_version: u32,
    sensor_schema_version: u32,
    initial_policy_seed: u64,
    opponent_mutation_rate: f32,
    opponent_mutation_sigma: f32,
    opponents: Vec<OpponentReport>,
    case_definitions: Vec<Case>,
    policies: Vec<PolicyReport>,
    active_comparisons: Vec<Comparison>,
}

fn load_boss(root: &Path) -> io::Result<BossModel> {
    let loaded = super::checkpoint::load(root).map_err(io::Error::other)?;
    if let Some(error) = loaded.recovery {
        return Err(io::Error::other(error));
    }
    let boss = loaded.boss.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("Boss checkpoint missing in {}", root.display())))?;
    if boss.model_version != MODEL_FORMAT_VERSION || !boss.neural_net.as_ref().is_some_and(|net| net.is_compatible()) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("Boss checkpoint in {} needs a compatible v{MODEL_FORMAT_VERSION} policy", root.display())));
    }
    Ok(super::prepare_boss(boss))
}

pub(super) fn run_boss_progress_panel(
    previous_model_dir: &Path,
    threads: usize,
) -> Result<BossProgressReport, Box<dyn std::error::Error>> {
    let active = load_boss(Path::new("models"))?;
    let previous = load_boss(previous_model_dir)?;
    let (initial, _) = with_game_rng(Pcg32::new(INITIAL_BOSS_SEED), BossModel::default);
    let opponents = build_opponents();
    let opponent_reports = opponents.iter().map(|entry| Ok(OpponentReport {
        id: entry.id,
        origin: entry.origin,
        mutation_seed: entry.mutation_seed,
        effective_model_hash: effective_hash(&entry.director)?,
    })).collect::<Result<_, serde_json::Error>>()?;
    let cases = build_cases(&opponents);
    let all: Vec<_> = (0..cases.len()).collect();
    let by_opponent = scopes(&cases, |case| case.opponent);
    let by_scenario = scopes(&cases, |case| case.scenario);
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
    let mut policies = Vec::new();
    for (id, origin, boss) in [
        ("active", "models".to_owned(), active),
        ("previous_published", previous_model_dir.display().to_string(), previous),
        ("seeded_initial", "fixed seed, untrained neural policy".to_owned(), initial),
    ] {
        println!("[fitness-audit] boss {id}: {} paired cases", cases.len());
        let rows: Vec<_> = pool.install(|| cases.par_iter()
            .map(|&case| evaluate(case, &boss, &opponents[case.opponent_index].director))
            .collect());
        let summarize = |indices: &[usize]| metrics(&rows, indices);
        policies.push(PolicyReport {
            id,
            origin,
            generation: boss.generation,
            model_version: boss.model_version,
            stored_fitness_version: boss.fitness_version,
            effective_model_hash: effective_hash(&boss)?,
            aggregate: summarize(&all),
            by_opponent: summarize_scopes(&by_opponent, summarize),
            by_scenario: summarize_scopes(&by_scenario, summarize),
            matches: rows,
        });
    }
    let active = &policies[0];
    let active_comparisons = policies[1..].iter().map(|reference| {
        let summarize = |indices: &[usize]| paired_metrics(&reference.matches, &active.matches, indices);
        Comparison {
            reference: reference.id,
            candidate: active.id,
            aggregate: summarize(&all),
            by_opponent: summarize_scopes(&by_opponent, summarize),
            by_scenario: summarize_scopes(&by_scenario, summarize),
        }
    }).collect();
    Ok(BossProgressReport {
        fitness_rules_version: FITNESS_RULES_VERSION,
        model_format_version: MODEL_FORMAT_VERSION,
        sensor_schema_version: SENSOR_SCHEMA_VERSION,
        initial_policy_seed: INITIAL_BOSS_SEED,
        opponent_mutation_rate: OPPONENT_MUTATION_RATE,
        opponent_mutation_sigma: OPPONENT_MUTATION_SIGMA,
        opponents: opponent_reports,
        case_definitions: cases,
        policies,
        active_comparisons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn fitness_audit_boss_panel_pairs_unique_seeds_and_diverse_opponents() {
        let opponents = build_opponents();
        let cases = build_cases(&opponents);
        assert_eq!((opponents.len(), cases.len()), (5, 30));
        assert_eq!(cases.iter().map(|case| case.seed).collect::<BTreeSet<_>>().len(), cases.len());
        assert_eq!(cases.iter().map(|case| case.boss_count).collect::<BTreeSet<_>>(), BTreeSet::from([1, 4, 8]));
        assert_eq!(scopes(&cases, |case| case.opponent).iter().map(|group| group.indices.len()).collect::<Vec<_>>(), [6; 5]);
        let canonical = ControlLeagueRoster::canonical();
        let selection: BTreeSet<_> = canonical.boss_opponents.iter().map(|(_, model)| effective_hash(model).unwrap()).collect();
        let original_holdout: BTreeSet<_> = ControlLeagueRoster::holdout().boss_opponents.iter()
            .map(|(_, model)| effective_hash(model).unwrap()).collect();
        let holdout: BTreeSet<_> = opponents.iter().map(|entry| effective_hash(&entry.director).unwrap()).collect();
        assert_eq!(holdout.len(), opponents.len());
        assert!(holdout.is_disjoint(&selection));
        assert!(holdout.is_disjoint(&original_holdout));
    }
}
