use std::path::Path;

use serde_json::json;

use super::fitness_audit_pairs::paired_fitness_scenarios;
use super::fitness_audit_panel::run_boss_progress_panel;
use super::models::{FITNESS_RULES_VERSION, MODEL_FORMAT_VERSION};
use super::sensors::SENSOR_SCHEMA_VERSION;
use crate::core::atomic_file;

pub(crate) fn run_fitness_audit(
    output: &Path,
    previous_models: &Path,
    threads: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let pairs = paired_fitness_scenarios();
    let progress = run_boss_progress_panel(previous_models, threads)?;
    let report = json!({
        "report_version": 1,
        "fitness_rules_version": FITNESS_RULES_VERSION,
        "sensor_schema_version": SENSOR_SCHEMA_VERSION,
        "model_format_version": MODEL_FORMAT_VERSION,
        "fitness": "Director utility v12; Boss fitness is its negative.",
        "same_outcome_pairs": pairs,
        "boss_progress": progress,
    });
    let mut encoded = serde_json::to_vec_pretty(&report)?;
    encoded.push(b'\n');
    atomic_file::write(output, &encoded)?;
    Ok(())
}
