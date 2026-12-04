use std::hint::black_box;
use std::time::{Duration, Instant};

use rayon::prelude::*;

use crate::ai::models::{BossModel, DirectorModel};
use crate::ai::simulation::{MatchResult, run_headless_simulation_with_boss_count};
use crate::allocation_profile;
use crate::core::time::MatchRules;

const MATCHES: usize = 12;
const SEED: u64 = 0x7000_1947;
const CAP_SECONDS: f32 = 300.0;

fn state_fingerprint(result: &MatchResult) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    let mut mix = |item: u64| { hash = (hash ^ item).wrapping_mul(0x100000001b3); };
    for item in [
        result.seed, u64::from(result.survival_time.to_bits()), result.boss_won as u64,
        result.boss_level.into(), result.total_bosses as u64, result.living_bosses as u64,
        result.altars_built as u64, result.altars_destroyed as u64, result.obelisks_deactivated as u64,
        u64::from(result.damage_dealt_to_boss.to_bits()), u64::from(result.director_points_spent.to_bits()),
        u64::from(result.total_altar_uptime_seconds.to_bits()), result.boss_dashes as u64,
    ] {
        mix(item);
    }
    for count in result.mobs_spawned_by_tier {
        mix(count as u64);
    }
    hash
}

fn run_batch(pool: &rayon::ThreadPool, boss: &BossModel, director: &DirectorModel) -> (u64, Vec<u64>) {
    pool.install(|| {
        (0..MATCHES).into_par_iter().map(|index| {
            let boss_count = if index % 2 == 0 { 1 } else { 4 };
            let result = run_headless_simulation_with_boss_count(
                boss, director, SEED + index as u64,
                MatchRules::with_cap_seconds(CAP_SECONDS), boss_count,
            );
            let ticks = (result.survival_time * crate::core::time::SIM_TICKS_PER_SECOND as f32).round() as u64;
            (ticks, state_fingerprint(&result))
        }).collect::<Vec<_>>()
    }).into_iter().fold((0, Vec::with_capacity(MATCHES)), |(ticks, mut digests), (matched, digest)| {
        digests.push(digest);
        (ticks + matched, digests)
    })
}

fn clone_cost(boss: &BossModel) {
    for _ in 0..12 {
        black_box(black_box(boss).clone());
    }
    let mut durations = [Duration::ZERO; 160];
    for duration in &mut durations {
        let start = Instant::now();
        let clone = black_box(black_box(boss).clone());
        *duration = start.elapsed();
        drop(clone);
    }
    let (p50, p95, p99) = super::summarize_us(&mut durations);
    let (clone, heap) = allocation_profile::measure(|| black_box(black_box(boss).clone()));
    let allocations = heap.total();
    println!("TRAIN_CLONE,boss_policy,{p50:.3},{p95:.3},{p99:.3},{},{},{}",
        allocations.allocations, allocations.requested_bytes,
        heap.end_live_bytes.saturating_sub(heap.start_live_bytes));
    drop(clone);
}

fn match_setup_clone_cost(boss: &BossModel, director: &DirectorModel) {
    use super::audit_timing::{Section, measure_section};

    let mut durations = [Duration::ZERO; 64];
    for (index, duration) in durations.iter_mut().enumerate() {
        let (_, sample) = measure_section(Section::PolicyClone, || black_box(
            run_headless_simulation_with_boss_count(
                boss, director, SEED + index as u64, MatchRules::with_cap_seconds(0.05), 1,
            ),
        ));
        assert_eq!(sample.calls(Section::PolicyClone), 1);
        *duration = sample.duration(Section::PolicyClone);
    }
    let (p50, p95, p99) = super::summarize_us(&mut durations);
    println!("TRAIN_SETUP_CLONE,boss_policy,64,{p50:.3},{p95:.3},{p99:.3}");
}

pub(crate) fn run() {
    let (boss, director) = crate::ai::load_trained_models();
    let (Some(boss), Some(director)) = (boss, director) else {
        eprintln!("Для замера обучения нужна согласованная активная пара моделей.");
        std::process::exit(1);
    };
    println!("TRAIN_CLONE_COLUMNS,role,p50_us,p95_us,p99_us,allocations,requested_bytes,retained_bytes");
    clone_cost(&boss);
    println!("TRAIN_SETUP_CLONE_COLUMNS,role,samples,p50_us,p95_us,p99_us");
    match_setup_clone_cost(&boss, &director);
    println!("TRAIN_BATCH_SETUP,matches={MATCHES},seed_base={SEED},cap_s={CAP_SECONDS},bosses=alternating_1_and_4");
    println!("TRAIN_BATCH_COLUMNS,workers,wall_s,ticks,ticks_per_s,matches_per_min,rust_heap_idle_bytes,rust_heap_peak_bytes,rust_heap_end_bytes,batch_peak_delta_bytes,match_digest");
    let mut baseline = None;
    for workers in [1, 4, 8] {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(workers).build().expect("Rayon audit pool");
        pool.broadcast(|_| {});
        pool.install(|| {
            black_box(run_headless_simulation_with_boss_count(
                &boss, &director, SEED, MatchRules::with_cap_seconds(2.0), 1,
            ));
        });
        let mut times = [Duration::ZERO; 2];
        for duration in &mut times {
            let start = Instant::now();
            let batch = run_batch(&pool, &boss, &director);
            *duration = start.elapsed();
            assert_eq!(baseline.get_or_insert_with(|| batch.clone()), &batch, "training result drift");
        }
        let (batch, heap) = allocation_profile::measure(|| run_batch(&pool, &boss, &director));
        assert_eq!(baseline.as_ref().unwrap(), &batch, "profiled training result drift");
        if std::env::var_os("ANTI_VS_ECS_PROFILE_RAW").is_some() {
            for (index, elapsed) in times.iter().enumerate() {
                println!("TRAIN_TIME_RAW,{workers},{index},{}", elapsed.as_nanos());
            }
            for (index, digest) in batch.1.iter().enumerate() {
                println!("TRAIN_MATCH_RAW,{workers},{index},{},{digest:016x}", SEED + index as u64);
            }
        }
        let seconds = (times[0].as_secs_f64() + times[1].as_secs_f64()) * 0.5;
        let ticks = batch.0;
        let digest = batch.1.iter().fold(0xcbf29ce484222325_u64, |hash, digest| {
            (hash ^ digest).wrapping_mul(0x100000001b3)
        });
        println!("TRAIN_BATCH,{workers},{seconds:.3},{ticks},{:.1},{:.1},{},{},{},{},{digest:016x}",
            ticks as f64 / seconds, MATCHES as f64 * 60.0 / seconds, heap.start_live_bytes,
            heap.peak_live_bytes, heap.end_live_bytes, heap.peak_live_bytes.saturating_sub(heap.start_live_bytes));
    }
}
