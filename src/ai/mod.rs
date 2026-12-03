mod checkpoint;
pub(crate) use checkpoint::content_hash_hex;
pub(crate) use checkpoint::{stage_release as stage_release_models, verify_release as verify_release_models};
pub(crate) mod fitness_audit;
mod fitness_audit_pairs;
mod fitness_audit_panel;
pub mod flow_field;
pub mod league;
pub mod models;
pub mod neural_net;
pub mod pathing;
#[cfg(feature = "sensor-ablation")]
pub(crate) mod sensor_ablation;
#[cfg(feature = "sensor-ablation")]
pub(crate) mod sensor_ablation_features;
pub(crate) mod sensor_audit;
pub mod sensors;
pub mod simulation;
pub mod trainer;
pub(crate) mod training_journal;

use std::path::Path;
use crate::ai::models::{BossModel, DirectorModel, invalidate_stale_fitness};

pub fn load_trained_models() -> (Option<BossModel>, Option<DirectorModel>) {
    match checkpoint::load(Path::new("models")) {
        Ok(models) => prepare_loaded_models(models),
        Err(error) => {
            eprintln!("[МОДЕЛИ] {error}");
            (None, None)
        }
    }
}

pub(super) fn load_models_for_training(root: &Path) -> std::io::Result<(Option<BossModel>, Option<DirectorModel>)> {
    match checkpoint::load(root) {
        Ok(mut models) => {
            if (models.boss.is_none() || models.director.is_none())
                && let Some(error) = models.recovery.take()
            {
                return Err(std::io::Error::other(error));
            }
            Ok(prepare_loaded_models(models))
        }
        Err(checkpoint::LoadError::Absent(_)) => Ok((None, None)),
        Err(error) => Err(std::io::Error::other(error)),
    }
}

fn prepare_loaded_models(models: checkpoint::LoadedModels) -> (Option<BossModel>, Option<DirectorModel>) {
    if let Some(error) = models.recovery {
        eprintln!("[МОДЕЛИ] Загружены доступные резервные данные. Причина — {error}");
    }
    (models.boss.map(prepare_boss), models.director.map(prepare_director))
}

pub fn load_trained_boss_model() -> Option<BossModel> {
    load_trained_models().0
}

fn reset_legacy_policy(model_version: u32, fitness_version: u32) -> bool {
    // Before v11 these versions were coupled and old policy files could lack model_version.
    model_version < 11 && fitness_version < 11
}

fn prepare_boss(mut model: BossModel) -> BossModel {
    let default_w = crate::ai::models::default_weapon_priorities();
    while model.weapon_priorities.len() < default_w.len() {
        let idx = model.weapon_priorities.len();
        model.weapon_priorities.push(default_w[idx]);
    }
    let default_p = crate::ai::models::default_passive_priorities();
    while model.passive_priorities.len() < default_p.len() {
        let idx = model.passive_priorities.len();
        model.passive_priorities.push(default_p[idx]);
    }
    let default_a = crate::ai::models::default_combo_archetype_weights();
    while model.combo_archetype_weights.len() < default_a.len() {
        let idx = model.combo_archetype_weights.len();
        model.combo_archetype_weights.push(default_a[idx]);
    }
    if model.synergy_seeking_weight <= 0.01 {
        model.synergy_seeking_weight = crate::ai::models::default_synergy_seeking_weight();
    }
    let net_compatible = model
        .neural_net
        .as_mut()
        .map_or(false, |net| net.upgrade_input_schema());
    if !net_compatible {
        model.neural_net = Some(crate::ai::neural_net::NeuralNet::new());
        model.fitness = f32::NEG_INFINITY;
    }
    invalidate_stale_fitness(&mut model.fitness, model.fitness_version);
    if reset_legacy_policy(model.model_version, model.fitness_version) {
        model.generation = 0;
        model.neural_net = Some(crate::ai::neural_net::NeuralNet::new());
    }
    if let Some(net) = &model.neural_net {
        model.total_synapses = net.total_synapses();
    }
    model
}

fn prepare_director(mut model: DirectorModel) -> DirectorModel {
    let default_s = crate::ai::models::default_squad_weights();
    while model.squad_spawn_weights.len() < default_s.len() {
        let idx = model.squad_spawn_weights.len();
        model.squad_spawn_weights.push(default_s[idx]);
    }
    let net_compatible = model
        .neural_net
        .as_mut()
        .map_or(false, |net| net.upgrade_input_schema());
    if !net_compatible {
        model.neural_net = Some(crate::ai::neural_net::DirectorBrainNet::new());
        model.fitness = f32::NEG_INFINITY;
    }
    invalidate_stale_fitness(&mut model.fitness, model.fitness_version);
    if reset_legacy_policy(model.model_version, model.fitness_version) {
        model.generation = 0;
        model.neural_net = Some(crate::ai::neural_net::DirectorBrainNet::new());
    }
    if let Some(net) = &model.neural_net {
        model.total_synapses = net.total_synapses();
    }
    model
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::models::{FITNESS_RULES_VERSION, MODEL_FORMAT_VERSION};

    #[test]
    fn fitness_rules_migration_preserves_v11_policies() {
        let boss = BossModel {
            model_version: MODEL_FORMAT_VERSION,
            fitness_version: 11,
            generation: 42,
            fitness: 130.0,
            ..BossModel::default()
        };
        let director = DirectorModel {
            model_version: MODEL_FORMAT_VERSION,
            fitness_version: 11,
            generation: 39,
            fitness: -130.0,
            ..DirectorModel::default()
        };
        let boss_weights = serde_json::to_vec(&boss.neural_net).unwrap();
        let director_weights = serde_json::to_vec(&director.neural_net).unwrap();

        let mut boss = prepare_boss(boss);
        let director = prepare_director(director);
        assert_eq!(boss.fitness, f32::NEG_INFINITY);
        assert_eq!(director.fitness, f32::NEG_INFINITY);
        assert_eq!((boss.fitness_version, director.fitness_version), (11, 11));
        assert_eq!((boss.generation, director.generation), (42, 39));
        assert_eq!(serde_json::to_vec(&boss.neural_net).unwrap(), boss_weights);
        assert_eq!(serde_json::to_vec(&director.neural_net).unwrap(), director_weights);

        let round_trip_boss: BossModel = serde_json::from_slice(&serde_json::to_vec(&boss).unwrap()).unwrap();
        let round_trip_director: DirectorModel = serde_json::from_slice(&serde_json::to_vec(&director).unwrap()).unwrap();
        assert_eq!(round_trip_boss.fitness, f32::NEG_INFINITY);
        assert_eq!(round_trip_director.fitness, f32::NEG_INFINITY);

        boss.fitness_version = FITNESS_RULES_VERSION;
        boss.fitness = 131.0;
        assert_eq!(prepare_boss(boss).fitness, 131.0);
    }
}
