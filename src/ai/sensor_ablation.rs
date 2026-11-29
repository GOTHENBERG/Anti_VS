use std::io;
use std::path::Path;

use macroquad::prelude::{Vec2, vec2};
use rayon::prelude::*;
use serde::Serialize;

use super::league::ControlLeagueRoster;
use super::models::{BossModel, DirectorModel, FITNESS_RULES_VERSION, MODEL_FORMAT_VERSION};
use super::sensor_ablation_features::{Ablation, with_ablation};
use super::sensors::SENSOR_SCHEMA_VERSION;
use super::simulation::{MatchResult, run_headless_simulation_with_audit_setup};
use super::trainer::director_utility;
use crate::content::{mobs::spawn_single_mob_at_pos, structures::spawn_tier_altar};
use crate::core::random::{Pcg32, with_game_rng};
use crate::core::time::MatchRules;
use crate::core::{MAP_HEIGHT, MAP_WIDTH, atomic_file, rand};
use crate::ecs::world::World;

const SEARCH_SEEDS: [u64; 2] = [0xC411_BA7E_0000, 0xC411_BA7E_0100];
const SEARCH_ROUNDS: u64 = 2;
const MUTANTS_PER_ROUND: u64 = 2;
const MUTATION_RATE: f32 = 0.06;
const MUTATION_SIGMA: f32 = 0.08;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Role {
    Boss,
    Director,
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Self::Boss => "boss",
            Self::Director => "director",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Scene {
    Natural,
    MixedHorde,
    Titan17,
    Titan18,
    DistantAllies,
    SpatialRoutes,
}

impl Scene {
    fn boss_count(self) -> usize {
        match self {
            Self::DistantAllies => 8,
            Self::SpatialRoutes => 4,
            _ => 1,
        }
    }

    fn setup(self, world: &mut World) {
        let center = world.bosses[0].boss_pos;
        match self {
            Self::Natural => {}
            Self::MixedHorde => {
                spawn_ring(world, center, 24, 90.0, &[1, 1, 2, 3]);
                spawn_ring(world, center, 36, 210.0, &[1, 2, 3, 4, 6]);
            }
            Self::Titan17 | Self::Titan18 => {
                let tier = if self == Self::Titan17 { 17 } else { 18 };
                let angle = rand::gen_range(0.0, std::f32::consts::TAU);
                spawn_single_mob_at_pos(world, tier, center + vec2(angle.cos(), angle.sin()) * 260.0);
            }
            Self::DistantAllies => {
                let near = vec2(MAP_WIDTH * 0.22, MAP_HEIGHT * 0.24);
                let far = vec2(MAP_WIDTH * 0.78, MAP_HEIGHT * 0.76);
                let flip = rand::gen_range(0.0, 1.0) < 0.5;
                let (near, far) = if flip { (far, near) } else { (near, far) };
                for (slot, player) in world.bosses.iter_mut().enumerate() {
                    let origin = if slot < 5 { near } else { far };
                    let angle = slot as f32 * std::f32::consts::TAU / 8.0;
                    player.boss_pos = origin + vec2(angle.cos(), angle.sin()) * 110.0;
                }
                spawn_ring(world, near, 24, 170.0, &[1, 2, 3, 4]);
                spawn_ring(world, far, 24, 240.0, &[1, 3, 4, 7]);
            }
            Self::SpatialRoutes => {
                for (tier, offset) in [
                    (1, vec2(-620.0, 240.0)),
                    (3, vec2(560.0, -380.0)),
                    (5, vec2(310.0, 790.0)),
                ] {
                    spawn_tier_altar(world, center + offset, tier);
                }
                spawn_ring(world, center, 36, 355.0, &[1, 2, 3, 4]);
            }
        }
    }
}

fn spawn_ring(world: &mut World, center: Vec2, count: usize, radius: f32, tiers: &[u8]) {
    let phase = rand::gen_range(0.0, std::f32::consts::TAU);
    for index in 0..count {
        let angle = phase + index as f32 * std::f32::consts::TAU / count as f32;
        let radius = radius + rand::gen_range(-18.0, 18.0);
        let position = center + Vec2::new(angle.cos(), angle.sin()) * radius;
        spawn_single_mob_at_pos(world, tiers[index % tiers.len()], position);
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
struct Case {
    scene: Scene,
    seed: u64,
    opponent: usize,
    boss_count: usize,
    cap_secs: u16,
}

impl Case {
    fn new(scene: Scene, seed: u64, opponent: usize, cap_secs: u16) -> Self {
        Self { scene, seed, opponent, boss_count: scene.boss_count(), cap_secs }
    }
}

fn selection_cases() -> Vec<Case> {
    [Scene::MixedHorde, Scene::Titan17, Scene::Titan18, Scene::DistantAllies, Scene::SpatialRoutes]
        .into_iter().enumerate()
        .map(|(index, scene)| Case::new(scene, 0x5E1E_C700 + index as u64, index % 4, 30))
        .collect()
}

fn holdout_cases() -> Vec<Case> {
    [Scene::Natural, Scene::MixedHorde, Scene::Titan17, Scene::Titan18, Scene::DistantAllies, Scene::SpatialRoutes]
        .into_iter().enumerate()
        .flat_map(|(index, scene)| {
            (0..2).map(move |trial| {
                let seed = 0xB704_A000 + (index * 16 + trial * 3) as u64;
                let cap = if scene == Scene::Natural { 120 } else { 60 };
                Case::new(scene, seed, (index + trial * 2) % 4, cap)
            })
        })
        .collect()
}

#[derive(Clone)]
enum Policy {
    Boss(BossModel),
    Director(DirectorModel),
}

impl Policy {
    fn role(&self) -> Role {
        match self {
            Self::Boss(_) => Role::Boss,
            Self::Director(_) => Role::Director,
        }
    }

    fn mutated(&self, seed: u64) -> Self {
        let mut candidate = self.clone();
        with_game_rng(Pcg32::new(seed), || match &mut candidate {
            Self::Boss(model) => model.neural_net.as_mut().unwrap().mutate(MUTATION_RATE, MUTATION_SIGMA),
            Self::Director(model) => model.neural_net.as_mut().unwrap().mutate(MUTATION_RATE, MUTATION_SIGMA),
        });
        candidate
    }

    fn hash(&self) -> Result<String, serde_json::Error> {
        match self {
            Self::Boss(model) => model_hash(model),
            Self::Director(model) => model_hash(model),
        }
    }
}

fn model_hash(model: &impl Serialize) -> Result<String, serde_json::Error> {
    Ok(super::content_hash_hex(&serde_json::to_vec(model)?))
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct Outcome {
    fitness: f64,
    won: bool,
    survival_secs: f32,
    damage_to_bosses: f32,
    living_bosses: usize,
}

impl Outcome {
    fn new(role: Role, result: MatchResult) -> Self {
        let director_fitness = f64::from(director_utility(&result));
        let (fitness, won) = match role {
            Role::Boss => (-director_fitness, result.boss_won),
            Role::Director => (director_fitness, !result.boss_won),
        };
        Self {
            fitness,
            won,
            survival_secs: result.survival_time,
            damage_to_bosses: result.damage_dealt_to_boss,
            living_bosses: result.living_bosses,
        }
    }
}

fn play(
    policy: &Policy,
    ablation: Ablation,
    opponents: &ControlLeagueRoster,
    case: Case,
) -> Outcome {
    let (boss, director) = match policy {
        Policy::Boss(model) => (model, &opponents.boss_opponents[case.opponent].1),
        Policy::Director(model) => (&opponents.director_opponents[case.opponent].1, model),
    };
    let result = with_ablation(ablation, || run_headless_simulation_with_audit_setup(
        boss, director, case.seed, MatchRules::with_cap_seconds(f32::from(case.cap_secs)),
        case.boss_count, |world| case.scene.setup(world),
    ));
    Outcome::new(policy.role(), result)
}

fn evaluate(
    policy: &Policy,
    ablation: Ablation,
    opponents: &ControlLeagueRoster,
    cases: &[Case],
) -> Vec<Outcome> {
    cases.par_iter().map(|&case| play(policy, ablation, opponents, case)).collect()
}

fn mean_fitness(outcomes: &[Outcome]) -> f64 {
    outcomes.iter().map(|outcome| outcome.fitness).sum::<f64>() / outcomes.len() as f64
}

#[derive(Serialize)]
struct MutationTrial {
    round: u64,
    seed: u64,
    selection_fitness: f64,
}

#[derive(Serialize)]
struct SearchResult {
    search_seed: u64,
    initial_selection_fitness: f64,
    selection_fitness: f64,
    champion_hash: String,
    accepted_seeds: Vec<u64>,
    mutations: Vec<MutationTrial>,
    holdout: Vec<Outcome>,
}

fn calibrate(
    initial: &Policy,
    ablation: Ablation,
    initial_selection_fitness: f64,
    search_seed: u64,
    selection: (&ControlLeagueRoster, &[Case]),
    holdout: (&ControlLeagueRoster, &[Case]),
) -> Result<SearchResult, serde_json::Error> {
    let mut champion = initial.clone();
    let mut score = initial_selection_fitness;
    let mut mutations = Vec::new();
    let mut accepted_seeds = Vec::new();
    for round in 0..SEARCH_ROUNDS {
        // All siblings mutate the same incumbent. The next round starts only after
        // every sibling has been scored, with strict fitness improvement as the tie-break.
        let mut winner = None;
        for index in 0..MUTANTS_PER_ROUND {
            let seed = search_seed + round * MUTANTS_PER_ROUND + index;
            let candidate = champion.mutated(seed);
            let candidate_score = mean_fitness(&evaluate(&candidate, ablation, selection.0, selection.1));
            mutations.push(MutationTrial { round, seed, selection_fitness: candidate_score });
            if candidate_score > score {
                score = candidate_score;
                winner = Some((seed, candidate));
            }
        }
        if let Some((seed, candidate)) = winner {
            champion = candidate;
            accepted_seeds.push(seed);
        }
    }
    Ok(SearchResult {
        search_seed,
        initial_selection_fitness,
        selection_fitness: score,
        champion_hash: champion.hash()?,
        accepted_seeds,
        mutations,
        holdout: evaluate(&champion, ablation, holdout.0, holdout.1),
    })
}

#[derive(Serialize)]
struct ArmResult {
    variant: &'static str,
    fixed_holdout: Vec<Outcome>,
    calibrated: Vec<SearchResult>,
}

#[derive(Serialize)]
struct PairedScene {
    scene: Scene,
    matches: usize,
    reference_mean_fitness: f64,
    candidate_mean_fitness: f64,
    mean_fitness_delta: f64,
    worst_fitness_delta: f64,
    best_fitness_delta: f64,
    reference_wins: usize,
    candidate_wins: usize,
    improvements: usize,
    regressions: usize,
}

#[derive(Serialize)]
struct PairedSummary {
    mean_fitness_delta: f64,
    worst_fitness_delta: f64,
    best_fitness_delta: f64,
    reference_wins: usize,
    candidate_wins: usize,
    improvements: usize,
    regressions: usize,
    by_scene: Vec<PairedScene>,
}

fn paired_summary(cases: &[Case], reference: &[Outcome], candidate: &[Outcome]) -> PairedSummary {
    assert_eq!(reference.len(), cases.len());
    assert_eq!(candidate.len(), cases.len());
    let pairs = reference.iter().zip(candidate);
    let deltas: Vec<_> = pairs.clone().map(|(old, new)| new.fitness - old.fitness).collect();
    let worst = |values: &[f64]| values.iter().copied().fold(f64::INFINITY, f64::min);
    let best = |values: &[f64]| values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut by_scene = Vec::new();
    for case in cases {
        if by_scene.iter().any(|summary: &PairedScene| summary.scene == case.scene) {
            continue;
        }
        let indices: Vec<_> = cases.iter().enumerate().filter_map(|(index, peer)|
            (peer.scene == case.scene).then_some(index)).collect();
        let count = indices.len();
        let scene_deltas: Vec<_> = indices.iter().map(|&index| deltas[index]).collect();
        by_scene.push(PairedScene {
            scene: case.scene,
            matches: count,
            reference_mean_fitness: indices.iter().map(|&index| reference[index].fitness).sum::<f64>() / count as f64,
            candidate_mean_fitness: indices.iter().map(|&index| candidate[index].fitness).sum::<f64>() / count as f64,
            mean_fitness_delta: scene_deltas.iter().sum::<f64>() / count as f64,
            worst_fitness_delta: worst(&scene_deltas),
            best_fitness_delta: best(&scene_deltas),
            reference_wins: indices.iter().filter(|&&index| reference[index].won).count(),
            candidate_wins: indices.iter().filter(|&&index| candidate[index].won).count(),
            improvements: scene_deltas.iter().filter(|&&delta| delta > 0.0).count(),
            regressions: scene_deltas.iter().filter(|&&delta| delta < 0.0).count(),
        });
    }
    PairedSummary {
        mean_fitness_delta: deltas.iter().sum::<f64>() / cases.len() as f64,
        worst_fitness_delta: worst(&deltas),
        best_fitness_delta: best(&deltas),
        reference_wins: reference.iter().filter(|outcome| outcome.won).count(),
        candidate_wins: candidate.iter().filter(|outcome| outcome.won).count(),
        improvements: deltas.iter().filter(|&&delta| delta > 0.0).count(),
        regressions: deltas.iter().filter(|&&delta| delta < 0.0).count(),
        by_scene,
    }
}

#[derive(Serialize)]
struct Comparison {
    reference: &'static str,
    candidate: &'static str,
    fixed_weights_sensitivity: PairedSummary,
    calibrated_holdout_by_seed: Vec<(u64, PairedSummary)>,
}

fn compare(cases: &[Case], reference: &ArmResult, candidate: &ArmResult) -> Comparison {
    Comparison {
        reference: reference.variant,
        candidate: candidate.variant,
        fixed_weights_sensitivity: paired_summary(cases, &reference.fixed_holdout, &candidate.fixed_holdout),
        calibrated_holdout_by_seed: reference.calibrated.iter().zip(&candidate.calibrated)
            .map(|(old, new)| {
                assert_eq!(old.search_seed, new.search_seed);
                (old.search_seed, paired_summary(cases, &old.holdout, &new.holdout))
            })
            .collect(),
    }
}

#[derive(Serialize)]
struct Opponent {
    name: &'static str,
    model_hash: String,
}

fn list_opponents(role: Role, roster: &ControlLeagueRoster) -> Result<Vec<Opponent>, serde_json::Error> {
    match role {
        Role::Boss => roster.boss_opponents.iter().map(|(name, model)| Ok(Opponent { name, model_hash: model_hash(model)? })).collect(),
        Role::Director => roster.director_opponents.iter().map(|(name, model)| Ok(Opponent { name, model_hash: model_hash(model)? })).collect(),
    }
}

#[derive(Serialize)]
struct RoleReport {
    role: Role,
    initial_model_hash: String,
    selection_opponents: Vec<Opponent>,
    holdout_opponents: Vec<Opponent>,
    arms: Vec<ArmResult>,
    comparisons: Vec<Comparison>,
}

fn analyze_role(
    policy: &Policy,
    selection: (&ControlLeagueRoster, &[Case]),
    holdout: (&ControlLeagueRoster, &[Case]),
) -> Result<RoleReport, serde_json::Error> {
    let role = policy.role();
    let arms = Ablation::ALL.into_iter().filter(|variant| {
        matches!(variant, Ablation::Baseline) || variant.is_boss() == (role == Role::Boss)
    }).map(|variant| {
        println!("[sensor-ablation] {} {}", role.name(), variant.id());
        let initial_selection_fitness = mean_fitness(&evaluate(policy, variant, selection.0, selection.1));
        let calibrated = SEARCH_SEEDS.into_iter().map(|search_seed|
            calibrate(policy, variant, initial_selection_fitness, search_seed, selection, holdout))
            .collect::<Result<_, _>>()?;
        let fixed_holdout = evaluate(policy, variant, holdout.0, holdout.1);
        Ok(ArmResult { variant: variant.id(), fixed_holdout, calibrated })
    }).collect::<Result<Vec<_>, serde_json::Error>>()?;

    let baseline = arms.iter().find(|arm| arm.variant == Ablation::Baseline.id()).unwrap();
    let mut comparisons: Vec<_> = arms.iter().filter(|arm| arm.variant != baseline.variant)
        .map(|arm| compare(holdout.1, baseline, arm)).collect();
    let (sham, titans) = match role {
        Role::Boss => (Ablation::BossTitanSlotsZero, Ablation::BossTitans),
        Role::Director => (Ablation::DirectorTitanSlotsZero, Ablation::DirectorTitans),
    };
    let sham = arms.iter().find(|arm| arm.variant == sham.id()).unwrap();
    let titans = arms.iter().find(|arm| arm.variant == titans.id()).unwrap();
    comparisons.push(compare(holdout.1, sham, titans));
    Ok(RoleReport {
        role,
        initial_model_hash: policy.hash()?,
        selection_opponents: list_opponents(role, selection.0)?,
        holdout_opponents: list_opponents(role, holdout.0)?,
        arms,
        comparisons,
    })
}

pub(crate) fn run_sensor_ablation(output: &Path, threads: usize) -> Result<(), Box<dyn std::error::Error>> {
    let ((models, selection, mut holdout), _) = with_game_rng(Pcg32::new(0xAB1A_7108), || (
        super::load_models_for_training(Path::new("models")),
        ControlLeagueRoster::canonical(),
        ControlLeagueRoster::holdout(),
    ));
    // The league mutates neural holdout opponents. Give its non-neural Boss a
    // distinct, fixed holdout configuration as well.
    let (name, heuristic) = &mut holdout.director_opponents[0];
    assert_eq!(*name, "boss_heuristic");
    *name = "boss_heuristic_holdout";
    heuristic.mob_repulsion_weight *= 1.2;
    heuristic.gem_attraction_weight *= 0.8;
    let (Some(boss), Some(director)) = models? else {
        return Err(io::Error::new(io::ErrorKind::NotFound, "active Boss and Director policies are required").into());
    };
    if boss.neural_net.is_none() || director.neural_net.is_none() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "both input policies must have neural networks").into());
    }
    let selection_cases = selection_cases();
    let holdout_cases = holdout_cases();
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
    let results = pool.install(|| {
        [Policy::Boss(boss), Policy::Director(director)].iter()
            .map(|policy| analyze_role(policy, (&selection, &selection_cases), (&holdout, &holdout_cases)))
            .collect::<Result<Vec<_>, _>>()
    })?;
    let report = serde_json::json!({
        "report_version": 1,
        "base_sensor_schema_version": SENSOR_SCHEMA_VERSION,
        "model_format_version": MODEL_FORMAT_VERSION,
        "fitness_rules_version": FITNESS_RULES_VERSION,
        "fixed_weights_sensitivity": "Same active starting weights under a changed representation; probes sensitivity.",
        "calibration": {
            "search_seeds": SEARCH_SEEDS,
            "rounds": SEARCH_ROUNDS,
            "mutants_per_round": MUTANTS_PER_ROUND,
            "mutation_rate": MUTATION_RATE,
            "mutation_sigma": MUTATION_SIGMA,
            "selection_criterion": "Mean role fitness v12; strictly better candidates replace the incumbent.",
            "holdout": "Same seeded cases across arms. Held out from search. Search streams reuse holdout cases.",
            "selection_matches_per_arm": selection_cases.len() * (1 + (SEARCH_SEEDS.len() as u64 * SEARCH_ROUNDS * MUTANTS_PER_ROUND) as usize),
            "holdout_matches_per_arm": holdout_cases.len() * (1 + SEARCH_SEEDS.len()),
        },
        "selection_cases": selection_cases,
        "holdout_cases": holdout_cases,
        "roles": results,
    });
    let mut encoded = serde_json::to_vec_pretty(&report)?;
    encoded.push(b'\n');
    atomic_file::write(output, &encoded)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensor_ablation_panels_have_disjoint_seeds_and_cover_stress_scenes() {
        let selection = selection_cases();
        let holdout = holdout_cases();
        assert_eq!((selection.len(), holdout.len()), (5, 12));
        let mut seeds = std::collections::BTreeSet::new();
        for case in selection.iter().chain(&holdout) {
            assert!(seeds.insert(case.seed));
            assert!(case.opponent < 4);
            assert_eq!(case.boss_count, case.scene.boss_count());
        }
        for scene in [Scene::MixedHorde, Scene::Titan17, Scene::Titan18, Scene::DistantAllies, Scene::SpatialRoutes] {
            assert_eq!(holdout.iter().filter(|case| case.scene == scene).count(), 2);
        }
    }

    #[test]
    fn sensor_ablation_setup_preserves_natural_matches() {
        let (boss, director) = with_game_rng(Pcg32::new(0xA814), || (BossModel::default(), DirectorModel::default())).0;
        let rules = MatchRules::with_cap_seconds(2.0);
        let normal = super::super::simulation::run_headless_simulation(&boss, &director, 88, rules);
        let audit = run_headless_simulation_with_audit_setup(&boss, &director, 88, rules, 1, |world| Scene::Natural.setup(world));
        assert_eq!(Outcome::new(Role::Boss, normal), Outcome::new(Role::Boss, audit));
    }
}
