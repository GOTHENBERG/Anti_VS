use std::mem::size_of;
use std::time::{Duration, Instant};

use crate::ai::models::{BossModel, DirectorModel};
use crate::allocation_profile::{self, AllocationCounters, AllocationSample, Phase};
use crate::core::time::{SIM_TICKS_PER_SECOND, ticks_to_seconds};
use crate::ecs::components::inventory::BossInventory;
use crate::ecs::systems::{movement::with_mob_parallel, tick::step_match_with_presentation};
use crate::ecs::world::World;
use crate::window_presentation::PresentationState;

use super::audit_timing::{self, Section};
use super::{DEFAULT_SPATIAL_BACKEND, MobLayout, benchmark_step, populate_bench_world, workload_fingerprint};

const SEED: u64 = 0xBA_DC_0F_FE;
const WARMUP: usize = 16;
const SAMPLES: usize = 64;
const COUNTS: [usize; 4] = [0, 1_000, 5_000, 20_000];
const BOSSES: [usize; 2] = [1, 4];
const LAYOUTS: [MobLayout; 2] = [MobLayout::Scattered, MobLayout::DenseHorde];

#[derive(Clone, Copy)]
struct Scenario {
    mobs: usize,
    bosses: usize,
    layout: MobLayout,
    late: bool,
}

impl Scenario {
    fn stage(self) -> &'static str {
        if self.late { "late" } else { "early" }
    }

    fn label(self) -> String {
        format!("{} {} mobs={} bosses={}", self.stage(), self.layout.label(), self.mobs, self.bosses)
    }

    fn build(self, boss_model: &BossModel) -> World {
        crate::core::rand::seed(SEED);
        crate::core::visual_rand::seed(SEED);
        let (second, projectiles, gems) = if self.late { (600, 320, 420) } else { (8, 16, 24) };
        let mut world = populate_bench_world(
            DEFAULT_SPATIAL_BACKEND, self.mobs, self.bosses, self.layout, false, projectiles, gems,
        );
        world.simulation_tick = second * SIM_TICKS_PER_SECOND;
        world.game_time = ticks_to_seconds(world.simulation_tick);
        world.boss_model = Some(boss_model.clone());
        if !self.late {
            world.acid_pools.clear();
            let mut early_altar = false;
            world.structures.retain(|structure| {
                use crate::content::structures::{STRUCTURE_OBELISK, is_altar_structure_type};
                if structure.structure_type == STRUCTURE_OBELISK {
                    true
                } else if !early_altar && is_altar_structure_type(structure.structure_type) {
                    early_altar = true;
                    true
                } else {
                    false
                }
            });
            for boss in world.bosses.iter_mut() {
                *boss.boss_inventory = BossInventory::new();
            }
        }
        for boss in world.bosses.iter_mut() {
            // An artificial 20k mob wave can otherwise terminate the sample mid-block.
            *boss.boss_health = crate::ecs::components::combat::Health::new(1_000_000.0);
        }
        // Keep the zero-mob control exact while still advancing the entire tick.
        if self.mobs == 0 {
            world.structures.clear();
        }
        world
    }

    fn step(self, presentation: &mut PresentationState, world: &mut World, director_model: &DirectorModel) {
        if self.mobs == 0 {
            step_match_with_presentation(presentation, world, None, |_, _| {}).expect("zero-mob control must stay in play");
        } else {
            benchmark_step(presentation, world, director_model);
        }
    }

    fn warm(self, presentation: &mut PresentationState, world: &mut World, director_model: &DirectorModel, ticks: usize) {
        for _ in 0..ticks {
            self.step(presentation, world, director_model);
        }
    }
}

#[derive(Clone, Copy)]
struct Percentiles {
    p50: f64,
    p95: f64,
    p99: f64,
}

impl Percentiles {
    fn sorted(values: &[f64]) -> Self {
        Self {
            p50: super::percentile_us(values, 0.50),
            p95: super::percentile_us(values, 0.95),
            p99: super::percentile_us(values, 0.99),
        }
    }

    fn durations(values: &mut [Duration]) -> Self {
        let (p50, p95, p99) = super::summarize_us(values);
        Self { p50, p95, p99 }
    }

    fn counts(values: impl Iterator<Item = usize>) -> Self {
        let mut values: Vec<_> = values.map(|value| value as f64).collect();
        values.sort_unstable_by(f64::total_cmp);
        Self::sorted(&values)
    }

    fn print(self, label: &str) {
        println!("{label} p50={:.2} p95={:.2} p99={:.2}", self.p50, self.p95, self.p99);
    }
}

fn fingerprint(world: &World) -> (u64, u32) {
    (workload_fingerprint(world), world.simulation_rng_preview())
}

fn capacity_bytes<T>(vec: &Vec<T>) -> usize {
    vec.capacity() * size_of::<T>()
}

fn print_capacity(world: &World) {
    println!("  CAPACITY slots mobs={} projectiles={} gems={} structures={} acid={} black_holes={} directors={} entity_vec_bytes={}",
        world.mobs.capacity(), world.projectiles.capacity(), world.gems.capacity(),
        world.structures.capacity(), world.acid_pools.capacity(), world.black_holes.capacity(),
        world.directors.capacity(),
        world.mobs.capacity_bytes() + world.projectiles.capacity_bytes() + world.gems.capacity_bytes()
            + world.structures.capacity_bytes() + world.acid_pools.capacity_bytes()
            + world.black_holes.capacity_bytes() + world.directors.capacity_bytes());
}

fn print_allocations(samples: &[AllocationSample], phase: Option<Phase>, name: &str) {
    let count = |field: fn(&AllocationCounters) -> usize| Percentiles::counts(samples.iter().map(|sample| {
        match phase {
            Some(phase) => field(sample.phase(phase)),
            None => field(&sample.total()),
        }
    }));
    count(|c| c.allocations).print(&format!("  ALLOC phase={name} metric=allocs"));
    count(|c| c.reallocations).print(&format!("  ALLOC phase={name} metric=reallocs"));
    count(|c| c.requested_bytes).print(&format!("  ALLOC phase={name} metric=requested_bytes"));
}

fn run_scenario(scenario: Scenario, boss_model: &BossModel, director_model: &DirectorModel) {
    let mut raw_tick = Vec::with_capacity(SAMPLES);
    let mut section_samples = Vec::with_capacity(SAMPLES);
    let mut allocation_samples = Vec::with_capacity(SAMPLES);
    let mut world = scenario.build(boss_model);
    let mut presentation = PresentationState::interactive();
    scenario.warm(&mut presentation, &mut world, director_model, WARMUP);
    let mut low_mob_count = world.mobs.len();
    let mut high_mob_count = low_mob_count;
    for _ in 0..SAMPLES {
        let start = Instant::now();
        scenario.step(&mut presentation, &mut world, director_model);
        raw_tick.push(start.elapsed());
        low_mob_count = low_mob_count.min(world.mobs.len());
        high_mob_count = high_mob_count.max(world.mobs.len());
    }
    let expected = fingerprint(&world);
    drop(world);

    let mut world = scenario.build(boss_model);
    let mut presentation = PresentationState::interactive();
    scenario.warm(&mut presentation, &mut world, director_model, WARMUP);
    for _ in 0..SAMPLES {
        section_samples.push(audit_timing::measure(|| scenario.step(&mut presentation, &mut world, director_model)).1);
    }
    assert_eq!(fingerprint(&world), expected, "{} in timing branch", scenario.label());
    drop(world);

    let ((mut world, mut presentation), setup) = allocation_profile::measure(|| (scenario.build(boss_model), PresentationState::interactive()));
    let (_, warmup) = allocation_profile::measure(|| scenario.warm(&mut presentation, &mut world, director_model, WARMUP));
    for _ in 0..SAMPLES {
        allocation_samples.push(allocation_profile::measure(|| scenario.step(&mut presentation, &mut world, director_model)).1);
    }
    let end = allocation_profile::live_bytes();
    let tick_peak = allocation_samples.iter().map(|sample| sample.peak_live_bytes)
        .fold(warmup.peak_live_bytes, usize::max);
    let peak = setup.peak_live_bytes.max(tick_peak);
    assert_eq!(fingerprint(&world), expected, "{} in allocation branch", scenario.label());

    println!("MATRIX {} sampled_mobs={low_mob_count}..{high_mob_count} state={:016x} rng={:08x}",
        scenario.label(), expected.0, expected.1);
    Percentiles::durations(&mut raw_tick).print("  TIMING_US tick_unprobed");
    for section in Section::ALL {
        let calls: u64 = section_samples.iter().map(|sample| sample.calls(section)).sum();
        let mut durations: Vec<_> = section_samples.iter().map(|sample| sample.duration(section)).collect();
        Percentiles::durations(&mut durations).print(&format!("  TIMING_US {} calls={calls}", section.name()));
    }
    let mut rebuild: Vec<_> = section_samples.iter().map(|sample| {
        sample.duration(Section::SpatialBeforeMovement)
            + sample.duration(Section::SpatialAfterMovement)
            + sample.duration(Section::SpatialRepair)
    }).collect();
    Percentiles::durations(&mut rebuild).print("  TIMING_US all_spatial_rebuilds");
    println!("  HEAP_BYTES idle={} setup_retained={} warmed_retained={} end_retained={} tick_peak={} scene_peak={} absolute_peak={peak}",
        setup.start_live_bytes,
        setup.end_live_bytes.saturating_sub(setup.start_live_bytes),
        warmup.end_live_bytes.saturating_sub(setup.start_live_bytes),
        end.saturating_sub(setup.start_live_bytes),
        tick_peak.saturating_sub(setup.start_live_bytes),
        peak.saturating_sub(setup.start_live_bytes));
    print_capacity(&world);

    if std::env::var_os("ANTI_VS_ECS_PROFILE_RAW").is_some() {
        for (index, (duration, sample)) in raw_tick.iter().zip(&allocation_samples).enumerate() {
            let counts = sample.total();
            println!("MATRIX_RAW,{index},{},{},{},{},{}", duration.as_nanos(), counts.allocations,
                counts.reallocations, counts.requested_bytes, sample.peak_live_bytes);
        }
        let over_budget = raw_tick.iter().filter(|&&duration| duration > Duration::from_millis(50)).count();
        println!("  TICK_GT_50MS count={over_budget} samples={}", raw_tick.len());
    }

    print_allocations(&allocation_samples, None, "total");
    for (phase, name) in [
        (Phase::Other, "other"), (Phase::Decisions, "decisions"), (Phase::Skills, "skills"),
        (Phase::Movement, "movement"), (Phase::Combat, "combat"), (Phase::Revives, "revives"),
    ] {
        print_allocations(&allocation_samples, Some(phase), name);
    }
}

fn measure_dispatch(
    scenario: Scenario,
    parallel: bool,
    boss_model: &BossModel,
    ticks: &mut Vec<Duration>,
    movement: &mut Vec<Duration>,
) -> (u64, u32) {
    let mut world = scenario.build(boss_model);
    let mut presentation = PresentationState::interactive();
    // Fix the mob count across measured ticks so the crossover refers to that
    // exact dispatch workload. The remaining interactive systems stay enabled.
    for structure in world.structures.iter_mut() {
        *structure.spawn_timer = -3600.0;
    }
    for slot in 0..world.mobs.len() {
        // The grid's synthetic tier 5 represents kamikaze contacts. Exclude
        // self-destruction from the fixed-count movement comparison.
        if world.mobs.row(slot).tier == 5 {
            world.mobs.tiers_mut()[slot] = 6;
        }
        let mob = world.mobs.row_mut(slot);
        *mob.health = crate::ecs::components::combat::Health::new(1_000_000.0);
    }
    let mut step = |world: &mut World| {
        step_match_with_presentation(&mut presentation, world, None, |_, _| {}).expect("dispatch control must stay in play");
    };
    with_mob_parallel(parallel, || {
        for _ in 0..8 {
            step(&mut world);
        }
        for _ in 0..24 {
            let start = Instant::now();
            let (_, sample) = audit_timing::measure_section(Section::MobLoop, || step(&mut world));
            ticks.push(start.elapsed());
            movement.push(sample.duration(Section::MobLoop));
        }
    });
    assert_eq!(world.mobs.len(), scenario.mobs, "{} changed count", scenario.label());
    fingerprint(&world)
}

fn dispatch_crossover(boss_model: &BossModel) {
    const PROBES: [usize; 12] = [0, 64, 128, 256, 512, 750, 1_000, 1_500, 2_500, 5_000, 10_000, 20_000];
    println!("DISPATCH_SETUP exact_mob_count=true warmup=8 samples_per_block=24 paired_blocks=3");
    for layout in LAYOUTS {
        for bosses in BOSSES {
            let mut sustained_win = Vec::with_capacity(PROBES.len());
            for mobs in PROBES {
                let scenario = Scenario { mobs, bosses, layout, late: true };
                let mut ticks: [Vec<Duration>; 2] = std::array::from_fn(|_| Vec::with_capacity(72));
                let mut movement: [Vec<Duration>; 2] = std::array::from_fn(|_| Vec::with_capacity(72));
                let mut reference = None;
                for block in 0..3 {
                    for offset in 0..2 {
                        let lane = (block + offset) % 2;
                        let digest = measure_dispatch(scenario, lane == 1, boss_model,
                            &mut ticks[lane], &mut movement[lane]);
                        assert_eq!(digest, *reference.get_or_insert(digest), "{} in paired dispatch", scenario.label());
                    }
                }

                let seq_tick = Percentiles::durations(&mut ticks[0]);
                let par_tick = Percentiles::durations(&mut ticks[1]);
                let seq_mob = Percentiles::durations(&mut movement[0]);
                let par_mob = Percentiles::durations(&mut movement[1]);
                let win = par_mob.p50 <= seq_mob.p50 * 0.95 && par_mob.p95 <= seq_mob.p95 * 0.95
                    && par_tick.p95 <= seq_tick.p95 * 1.05;
                sustained_win.push(win);
                let (state, rng) = reference.unwrap();
                println!("DISPATCH {} state={state:016x} rng={rng:08x} wins={win}", scenario.label());
                seq_tick.print("  TIMING_US seq_tick");
                par_tick.print("  TIMING_US rayon_tick");
                seq_mob.print("  TIMING_US seq_mob_loop");
                par_mob.print("  TIMING_US rayon_mob_loop");
            }
            let threshold = (0..PROBES.len()).find(|&index| sustained_win[index..].iter().all(|&wins| wins));
            match threshold {
                Some(index) => println!("CROSSOVER {} bosses={bosses} mobs={}", layout.label(), PROBES[index]),
                None => println!("CROSSOVER {} bosses={bosses} mobs=unresolved", layout.label()),
            }
        }
    }
}

pub(crate) fn run() {
    crate::core::rand::seed(SEED);
    let (boss, director) = crate::ai::load_trained_models();
    println!("MATRIX_SETUP rayon_threads={} warmup={WARMUP} samples={SAMPLES} boss_policy={} director_policy={}",
        rayon::current_num_threads(), if boss.is_some() { "active" } else { "default" },
        if director.is_some() { "active" } else { "default" });
    let boss = boss.unwrap_or_default();
    let director = director.unwrap_or_default();
    rayon::broadcast(|_| ());

    for late in [false, true] {
        for mobs in COUNTS {
            for layout in LAYOUTS {
                for bosses in BOSSES {
                    run_scenario(Scenario { mobs, bosses, layout, late }, &boss, &director);
                }
            }
        }
    }
    dispatch_crossover(&boss);
}
