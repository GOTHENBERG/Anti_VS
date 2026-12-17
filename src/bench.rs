use std::io::Write;
use std::time::{Duration, Instant};

use flate2::{Compression, write::ZlibEncoder};
use macroquad::prelude::*;

use crate::content::structures::{spawn_blood_altar, spawn_corner_obelisks, try_spawn_wall};
use crate::core::spatial_grid::{DEFAULT_SPATIAL_BACKEND, SpatialGrid, SpatialGridBackend};
use crate::core::time::{GameClock, MatchRules};
use crate::core::{MAP_HEIGHT, MAP_WIDTH};
use crate::ecs::components::combat::{DamageType, Faction, Health, Resistances, StatusEffects};
use crate::ecs::components::inventory::{PassiveSlot, PassiveType, WeaponSlot, WeaponType};
use anti_vs_sim::presentation::PresentationSink;
#[cfg(all(feature = "audit12", test))]
use crate::ecs::systems::tick::step_match;
use crate::ecs::systems::tick::step_match_with_presentation;
use crate::window_presentation::PresentationState;
use crate::ecs::world::{AcidPoolEntity, MobEntity, ProjectileEntity, SoulGemEntity, World};
use crate::network::session::{SNAPSHOT_CHUNK_PAYLOAD, SNAPSHOT_HEADER_LEN};
use crate::network::snapshot::WorldSnapshot;
use crate::network::snapshot_codec::{SnapshotDecoder, SnapshotEncoder};
use crate::render::font::GameFonts;
use crate::render::renderer::render_world;
use crate::render::sprites::floor_tile_range;
use crate::render::textures::GameTextures;
use crate::render::ui::render_director_ui;

pub(crate) mod audit_io;
pub(crate) mod network_live;
#[cfg(all(feature = "audit12", test))]
mod replication_samples;
#[cfg(feature = "allocation-profile")]
pub(crate) mod audit_matrix;
#[cfg(feature = "allocation-profile")]
pub(crate) use anti_vs_sim::audit_timing;
#[cfg(feature = "allocation-profile")]
pub(crate) mod audit_training;
#[cfg(feature = "allocation-profile")]
pub(crate) mod live_matrix;

#[derive(Clone, Copy)]
enum MobLayout {
    Scattered,
    DenseHorde,
}

impl MobLayout {
    fn label(self) -> &'static str {
        match self {
            Self::Scattered => "Scattered",
            Self::DenseHorde => "DenseHorde",
        }
    }
}

fn percentile_us(sorted_us: &[f64], pct: f64) -> f64 {
    if sorted_us.is_empty() {
        return 0.0;
    }
    let idx = (((sorted_us.len() - 1) as f64) * pct).round() as usize;
    sorted_us[idx.min(sorted_us.len() - 1)]
}

fn summarize_us(samples: &mut [Duration]) -> (f64, f64, f64) {
    let mut vals: Vec<f64> = samples
        .iter()
        .map(|d| d.as_secs_f64() * 1_000_000.0)
        .collect();
    vals.sort_by(|a, b| a.total_cmp(b));
    (
        percentile_us(&vals, 0.50),
        percentile_us(&vals, 0.95),
        percentile_us(&vals, 0.99),
    )
}

fn equip_benchmark_boss(inv: &mut crate::ecs::components::inventory::BossInventory) {
    inv.weapons = vec![
        WeaponSlot {
            kind: WeaponType::ArcaneScepter,
            level: 8,
            cooldown_timer: 0.0,
            base_cooldown: 0.35,
            damage: 32.0,
            is_evolved: false,
            limit_break_level: 0,
            bonus_projectiles: 2,
        },
        WeaponSlot {
            kind: WeaponType::BladeSquall,
            level: 8,
            cooldown_timer: 0.0,
            base_cooldown: 0.5,
            damage: 45.0,
            is_evolved: true,
            limit_break_level: 0,
            bonus_projectiles: 0,
        },
        WeaponSlot {
            kind: WeaponType::FireAura,
            level: 8,
            cooldown_timer: 0.0,
            base_cooldown: 0.5,
            damage: 40.0,
            is_evolved: false,
            limit_break_level: 0,
            bonus_projectiles: 0,
        },
        WeaponSlot {
            kind: WeaponType::ChainLightning,
            level: 8,
            cooldown_timer: 0.0,
            base_cooldown: 0.8,
            damage: 35.0,
            is_evolved: false,
            limit_break_level: 0,
            bonus_projectiles: 1,
        },
        WeaponSlot {
            kind: WeaponType::HolyHammer,
            level: 8,
            cooldown_timer: 0.0,
            base_cooldown: 0.7,
            damage: 38.0,
            is_evolved: false,
            limit_break_level: 0,
            bonus_projectiles: 0,
        },
        WeaponSlot {
            kind: WeaponType::NetherBlaze,
            level: 8,
            cooldown_timer: 0.0,
            base_cooldown: 0.6,
            damage: 55.0,
            is_evolved: true,
            limit_break_level: 0,
            bonus_projectiles: 0,
        },
    ];
    inv.passives = vec![
        PassiveSlot { kind: PassiveType::DivinityAura, level: 5 },
        PassiveSlot { kind: PassiveType::TeslaCoil, level: 5 },
        PassiveSlot { kind: PassiveType::UkuleleResonance, level: 3 },
        PassiveSlot { kind: PassiveType::CalamityMortar, level: 3 },
        PassiveSlot { kind: PassiveType::SoulHarvester, level: 3 },
        PassiveSlot { kind: PassiveType::GiantHeart, level: 5 },
    ];
}

fn spawn_bench_mobs(world: &mut World, count: usize, layout: MobLayout, centers: &[Vec2]) {
    world.mobs.reserve(count);
    for i in 0..count {
        let pos = match layout {
            MobLayout::Scattered => Vec2::new(
                100.0 + ((2137 * i) % 25_690) as f32,
                100.0 + ((1999 * i) % 17_070) as f32,
            ),
            MobLayout::DenseHorde => {
                if i % 5 == 0 {
                    Vec2::new(
                        100.0 + ((2137 * i) % 25_690) as f32,
                        100.0 + ((1999 * i) % 17_070) as f32,
                    )
                } else {
                    let c = centers[i % centers.len()];
                    let ring = 75.0 + ((i * 37) % 1100) as f32;
                    let ang = (i as f32) * 0.618_034 * std::f32::consts::TAU;
                    Vec2::new(
                        (c.x + ang.cos() * ring).clamp(40.0, MAP_WIDTH - 40.0),
                        (c.y + ang.sin() * ring).clamp(40.0, MAP_HEIGHT - 40.0),
                    )
                }
            }
        };
        let tier = ((i % 8) + 1) as u8;
        let id = 17 * i + 1;
        world.next_entity_id = world.next_entity_id.max(id + 1);
        let hp = if i % 40 == 0 { 20.0 } else { 25_000.0 };
        world.mobs.push(MobEntity {
            id,
            target_boss_id: None,
            pos,
            vel: Vec2::ZERO,
            speed: 65.0,
            health: Health::new(hp),
            resistances: Resistances::default(),
            status: StatusEffects::default(),
            damage: 0.0,
            tier,
            radius: 12.0,
            is_undead: tier == 1,
            is_elite: false,
            knockback_immune: false,
            knockback_vel: Vec2::ZERO,
            attack_timer: 0.0,
            is_hero: false,
            hero_enrage_timer: 0.0,
            hero_skill_timers: [0.0; 4],
            attack_count: 0,
            has_duplicated: false,
            owner_hero_id: None,
            last_hit_boss_id: None,
        });
    }
}

fn populate_bench_world(
    backend: SpatialGridBackend,
    mob_count: usize,
    boss_count: usize,
    layout: MobLayout,
    is_headless: bool,
    projectile_count: usize,
    gem_count: usize,
) -> World {
    let mut world = World::seeded(0xBADC_0FFE_E123_4567, is_headless);
    world.spatial_grid.set_backend(backend);

    let center = Vec2::new(MAP_WIDTH * 0.5, MAP_HEIGHT * 0.5);
    world.bosses.boss_pos[0] = center;
    world.bosses.boss_health[0] = Health::new(50_000.0);
    equip_benchmark_boss(&mut world.bosses.boss_inventory[0]);

    let mut boss_centers = vec![center];
    for p_idx in 1..boss_count {
        let angle = (p_idx as f32) * std::f32::consts::TAU / (boss_count as f32);
        let pos = center + Vec2::new(angle.cos(), angle.sin()) * 420.0;
        let id = (p_idx + 1) as u8;
        world.add_coop_boss(id, pos, format!("Coop-{}", id), p_idx as u8);
        if let Some(player) = world.bosses.others_mut().last() {
            *player.boss_health = Health::new(50_000.0);
            equip_benchmark_boss(player.boss_inventory);
        }
        boss_centers.push(pos);
    }

    // Алтари, обелиски и стены
    for k in 0..8 {
        let ang = (k as f32) * 0.785;
        spawn_blood_altar(
            &mut world,
            center + Vec2::new(ang.cos() * 480.0, ang.sin() * 420.0),
        );
    }
    spawn_corner_obelisks(&mut world);
    for w in 0..10 {
        let _ = try_spawn_wall(
            &mut world,
            Vec2::new(center.x - 300.0 + (w as f32) * 65.0, center.y + 320.0),
        );
    }

    spawn_bench_mobs(&mut world, mob_count, layout, &boss_centers);

    // Снаряды (смесь быстрых самонаводящихся босса и стрел Директора)
    for i in 0..projectile_count {
        let origin = boss_centers[i % boss_centers.len()];
        let angle = (i as f32) * 0.23;
        let dir = Vec2::new(angle.cos(), angle.sin());
        let is_boss = i % 4 != 0;
        let pid = world.alloc_id();
        world.projectiles.push(ProjectileEntity {
            id: pid,
            pos: origin + dir * (35.0 + (i % 7) as f32 * 28.0),
            prev_pos: origin + dir * (35.0 + (i % 7) as f32 * 28.0),
            vel: dir * if is_boss { 520.0 } else { 320.0 },
            damage: 18.0,
            damage_type: if i % 3 == 0 { DamageType::Fire } else { DamageType::Holy },
            armor_penetration: 0.35,
            lifetime: 2.5,
            radius: 10.0,
            pierce: if is_boss { 3 } else { 1 },
            faction: if is_boss { Faction::Boss } else { Faction::Director },
            owner_boss_id: if is_boss { Some((i % boss_count + 1) as u8) } else { None },
            source_weapon: if is_boss { Some(WeaponType::ArcaneScepter) } else { None },
            homing_strength: if is_boss && i % 2 == 0 { 6.0 } else { 0.0 },
        });
    }

    for i in 0..16 {
        let ang = (i as f32) * 0.39;
        let origin = boss_centers[i % boss_centers.len()];
        world.acid_pools.push(AcidPoolEntity { id: 0,
            pos: origin + Vec2::new(ang.cos(), ang.sin()) * 210.0,
            radius: 65.0,
            lifetime: 4.0,
            dps: 22.0,
            corrosive: i % 2 == 0,
            is_director_source: i % 5 == 0,
            owner_boss_id: Some((i % boss_count + 1) as u8),
        });
    }

    for i in 0..gem_count {
        let id = world.alloc_id();
        let ang = (i as f32) * 0.31;
        let r = 80.0 + ((i * 19) % 1400) as f32;
        world.gems.push(SoulGemEntity {
            id,
            pos: center + Vec2::new(ang.cos() * r, ang.sin() * r),
            xp_value: if i % 10 == 0 { 58.0 } else { 9.0 },
            is_magnet: false,
        });
    }

    world.rebuild_spatial_grid();
    world
}

/// Запускает полный набор бенчмарков Шага 4 в Release-сборке:
/// 1) Микротест перестроения и запросов (HashedLinked / DenseLinked / DenseCsr)
/// 2) Полный 20-Гц тик (0 / 1000 / 5000 / 20000 мобов, Scattered vs DenseHorde, 1 vs 4 боссов, headless seq + runtime par)
/// 3) Оценка реального сетевого трафика (from_world, JSON, zlib, чанки, MB/s, компактный бинарник)
pub fn run_step4_benchmarks() {
    println!("==========================================================================");
    println!(" STEP 4 BENCHMARK: Dense Linked vs Dense CSR (Full 20Hz Tick) & Network");
    println!("==========================================================================");

    run_spatial_microbenchmark();
    run_full_tick_matrix();
    run_network_traffic_benchmark();
}

fn run_spatial_microbenchmark() {
    println!("\n[1] SpatialGrid Microbenchmark (N=20,000 scattered mobs, 200 measured runs)");
    let n = 20_000;
    let mut positions = Vec::with_capacity(n);
    for i in 0..n {
        positions.push(Vec2::new(
            100.0 + ((2137 * i) % 25_690) as f32,
            100.0 + ((1999 * i) % 17_070) as f32,
        ));
    }
    let query_pts: Vec<Vec2> = (0..1024)
        .map(|i| {
            let cx = 5 + (191 * i) % 197;
            let cy = 5 + (103 * i) % 129;
            Vec2::new((cx as f32) * 128.0 - 192.0, (cy as f32) * 128.0 - 192.0)
        })
        .collect();
    let rays: Vec<(Vec2, Vec2)> = (0..128)
        .map(|i| {
            let a = query_pts[i * 8 % query_pts.len()];
            let ang = (i as f32) * 0.41;
            let len = if i % 16 == 0 { 1100.0 } else { 52.0 };
            (a, a + Vec2::new(ang.cos(), ang.sin()) * len)
        })
        .collect();

    for backend in [
        SpatialGridBackend::HashedLinked,
        SpatialGridBackend::DenseLinked,
        SpatialGridBackend::DenseCsr,
    ] {
        let mut grid = SpatialGrid::new_with_backend(MAP_WIDTH, MAP_HEIGHT, backend);
        let mut rebuild_samples = Vec::with_capacity(200);
        let mut cell20k_samples = Vec::with_capacity(120);
        let mut q3_samples = Vec::with_capacity(120);
        let mut q9_samples = Vec::with_capacity(120);
        let mut ray_samples = Vec::with_capacity(120);
        let mut q3_cands = 0usize;
        let mut q9_cands = 0usize;
        let mut ray_cands = 0usize;

        for _ in 0..20 {
            grid.rebuild_from_positions(&positions);
        }
        for _ in 0..200 {
            let t0 = Instant::now();
            grid.rebuild_from_positions(&positions);
            rebuild_samples.push(t0.elapsed());
        }

        let cell_coords: Vec<(usize, usize)> = positions
            .iter()
            .filter_map(|&p| grid.get_cell_coords(p))
            .collect();
        let mut scratch = Vec::with_capacity(256);

        for iter in 0..140 {
            let t0 = Instant::now();
            let mut checks_acc = 0usize;
            for (idx, &(cx, cy)) in cell_coords.iter().enumerate() {
                let mut seen = 0usize;
                grid.for_each_in_cell(cx, cy, |other| {
                    if other != idx {
                        seen += 1;
                    }
                    seen < 6
                });
                checks_acc += seen;
            }
            std::hint::black_box(checks_acc);
            if iter >= 20 {
                cell20k_samples.push(t0.elapsed());
            }

            let t1 = Instant::now();
            let mut sum3 = 0usize;
            for &pt in &query_pts {
                grid.query_nearby_into(pt, 128.0, &mut scratch);
                sum3 += scratch.len();
            }
            if iter >= 20 {
                q3_samples.push(t1.elapsed());
                q3_cands = sum3;
            }

            let t2 = Instant::now();
            let mut sum9 = 0usize;
            for &pt in &query_pts {
                grid.query_nearby_into(pt, 512.0, &mut scratch);
                sum9 += scratch.len();
            }
            if iter >= 20 {
                q9_samples.push(t2.elapsed());
                q9_cands = sum9;
            }

            let t3 = Instant::now();
            let mut ray_count = 0usize;
            let mut checksum = 0usize;
            for &(a, b) in &rays {
                grid.query_segment_thick(a, b, 30.0, |id| {
                    ray_count += 1;
                    checksum ^= id;
                });
            }
            std::hint::black_box((ray_count, checksum));
            if iter >= 20 {
                ray_samples.push(t3.elapsed());
                ray_cands = ray_count;
            }
        }

        let (rb_50, rb_95, rb_99) = summarize_us(&mut rebuild_samples);
        let (c20_50, c20_95, _) = summarize_us(&mut cell20k_samples);
        let (q3_50, q3_95, _) = summarize_us(&mut q3_samples);
        let (q9_50, q9_95, _) = summarize_us(&mut q9_samples);
        let (ry_50, ry_95, _) = summarize_us(&mut ray_samples);

        println!(
            "  {:<13} | rebuild {:6.1}/{:6.1}/{:6.1}us | 20k_cell {:6.1}/{:6.1}us | 1024x3x3 {:5.1}/{:5.1}us ({:5} cands) | 1024x9x9 {:5.1}/{:5.1}us ({:6} cands) | 128xSeg {:5.1}/{:5.1}us ({} cands)",
            format!("{:?}", backend),
            rb_50, rb_95, rb_99,
            c20_50, c20_95,
            q3_50, q3_95, q3_cands,
            q9_50, q9_95, q9_cands,
            ry_50, ry_95, ray_cands
        );
    }
}


fn benchmark_presentation(headless: bool) -> PresentationState {
    if headless {
        let mut presentation = PresentationState::default();
        presentation.set_suppressed(true);
        presentation
    } else {
        PresentationState::interactive()
    }
}

fn benchmark_step(presentation: &mut dyn PresentationSink, world: &mut World, director_model: &crate::ai::models::DirectorModel) {
    step_match_with_presentation(presentation, world, None, |world, sink| {
        crate::ai::simulation::update_director_policy_with_presentation(sink, world, world.game_time, director_model);
    }).expect("benchmark world must remain in play for its measurement window");
}

fn workload_fingerprint(world: &World) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    let mut mix = |value: u64| {
        hash = (hash ^ value).wrapping_mul(0x100000001b3);
    };
    mix(u64::from(world.simulation_tick));
    mix(world.bosses.boss_health[0].current.to_bits().into());
    mix(world.bosses.boss_pos[0].x.to_bits().into());
    mix(world.bosses.boss_pos[0].y.to_bits().into());
    mix(world.bosses.boss_inventory[0].current_xp.to_bits().into());
    for boss in world.bosses.others() {
        mix(u64::from(boss.id));
        mix(boss.boss_health.current.to_bits().into());
        mix(boss.boss_pos.x.to_bits().into());
        mix(boss.boss_pos.y.to_bits().into());
        mix(boss.boss_inventory.current_xp.to_bits().into());
    }
    mix(world.mobs.len() as u64);
    for mob in world.mobs.iter() {
        mix(mob.id as u64);
        mix(mob.pos.x.to_bits().into());
        mix(mob.pos.y.to_bits().into());
        mix(mob.health.current.to_bits().into());
        mix(mob.status.burn_timer.to_bits().into());
        mix(mob.status.poison_timer.to_bits().into());
    }
    mix(world.projectiles.len() as u64);
    for projectile in world.projectiles.iter() {
        mix(projectile.id as u64);
        mix(projectile.pos.x.to_bits().into());
        mix(projectile.pos.y.to_bits().into());
        mix(u64::from(projectile.pierce));
    }
    mix(world.gems.len() as u64);
    for gem in world.gems.iter() {
        mix(gem.id as u64);
        mix(gem.xp_value.to_bits().into());
    }
    hash
}

fn measure_tick_block(
    world: &mut World,
    director_model: &crate::ai::models::DirectorModel,
    samples: &mut Vec<Duration>,
) -> u64 {
    // Start each block from the same seeded scene. Keep the first tick in the sample
    // because the production cadence can make it the most expensive.
    let mut presentation = benchmark_presentation(world.is_headless);
    for _ in 0..MatchRules::DIRECTOR_DECISION_TICKS {
        let started = Instant::now();
        benchmark_step(&mut presentation, world, director_model);
        samples.push(started.elapsed());
    }
    workload_fingerprint(world)
}

#[cfg(feature = "allocation-profile")]
pub fn run_allocation_profile() {
    use crate::allocation_profile::{AllocationSample, Phase, measure};
    const WARMUP_TICKS: usize = 16;
    const MEASURED_TICKS: usize = 64;
    println!("Allocations per authoritative tick after {WARMUP_TICKS} warmup ticks ({MEASURED_TICKS} samples)");
    println!("Counters include worker threads and report requested bytes, including the new size of reallocations");

    for headless in [false, true] {
        let (_, sample) = measure(|| std::hint::black_box(World::seeded(0, headless)));
        let initialization = sample.total();
        println!("World initialization, headless={headless}: allocations={} reallocations={} bytes={}",
            initialization.allocations, initialization.reallocations, initialization.requested_bytes);
    }

    fn summarize(samples: &[AllocationSample], column: impl FnMut(&AllocationSample) -> usize) -> (usize, usize) {
        let mut values: Vec<_> = samples.iter().map(column).collect();
        values.sort_unstable();
        (values[(values.len() - 1) / 2], values[((values.len() - 1) * 95).div_ceil(100)])
    }

    let director_model = crate::ai::models::DirectorModel::default();
    for (mobs, bosses, headless) in [(1_000, 1, true), (20_000, 1, true), (20_000, 4, true), (20_000, 4, false)] {
        let mut world = populate_bench_world(DEFAULT_SPATIAL_BACKEND, mobs, bosses,
            MobLayout::DenseHorde, headless, 160, 180);
        let mut presentation = benchmark_presentation(headless);
        for _ in 0..WARMUP_TICKS {
            benchmark_step(&mut presentation, &mut world, &director_model);
        }
        let samples: Vec<_> = (0..MEASURED_TICKS)
            .map(|_| measure(|| benchmark_step(&mut presentation, &mut world, &director_model)).1)
            .collect();
        let counts = summarize(&samples, |sample| sample.total().allocations);
        let reallocs = summarize(&samples, |sample| sample.total().reallocations);
        let bytes = summarize(&samples, |sample| sample.total().requested_bytes);
        println!("mobs={mobs} bosses={bosses} headless={headless} | allocations={}/{} reallocations={}/{} bytes={}/{} (p50/p95)",
            counts.0, counts.1, reallocs.0, reallocs.1, bytes.0, bytes.1);
        for (phase, name) in [(Phase::Decisions, "decisions"), (Phase::Skills, "skills"),
            (Phase::Movement, "movement"), (Phase::Combat, "combat"), (Phase::Revives, "revives")]
        {
            let bytes = summarize(&samples, |sample| sample.phase(phase).requested_bytes);
            println!("  {name}: {}/{} B (p50/p95)", bytes.0, bytes.1);
        }

        if mobs == 20_000 && bosses == 4 && !headless {
            let build = || WorldSnapshot::from_frame_for(&world.replication_frame(), world.simulation_tick, Some(1));
            let build_samples: Vec<_> = (0..16).map(|_| measure(|| std::hint::black_box(build())).1).collect();
            let snapshot = build();
            let mut encoder = SnapshotEncoder::default();
            let mut decoder = SnapshotDecoder::default();
            decoder.decode(encoder.encode(&snapshot).unwrap()).unwrap();
            let encode_samples: Vec<_> = (0..16).map(|_| measure(|| {
                std::hint::black_box(encoder.encode(&snapshot).unwrap());
            }).1).collect();
            let payload = encoder.encode(&snapshot).unwrap();
            let decode_samples: Vec<_> = (0..16).map(|_| {
                measure(|| std::hint::black_box(decoder.decode(payload).unwrap())).1
            }).collect();
            for (name, samples) in [("snapshot build", build_samples), ("snapshot encode", encode_samples),
                ("snapshot decode", decode_samples)]
            {
                let bytes = summarize(&samples, |sample| sample.total().requested_bytes);
                let counts = summarize(&samples, |sample| sample.total().allocations);
                println!("  {name}: {}/{} allocations, {}/{} B (p50/p95 per snapshot)",
                    counts.0, counts.1, bytes.0, bytes.1);
            }
        }
    }
}

fn run_full_tick_matrix() {
    println!("\n[2] AUTHORITATIVE 20 Hz TICK | seeded scene, Director decision cadence included");
    let cases = [
        (0, 1, MobLayout::Scattered, true),
        (1_000, 1, MobLayout::Scattered, true),
        (1_000, 1, MobLayout::DenseHorde, true),
        (5_000, 1, MobLayout::Scattered, true),
        (5_000, 1, MobLayout::DenseHorde, true),
        (20_000, 1, MobLayout::Scattered, true),
        (20_000, 1, MobLayout::DenseHorde, true),
        (20_000, 4, MobLayout::DenseHorde, true),
        (20_000, 1, MobLayout::DenseHorde, false),
        (20_000, 4, MobLayout::DenseHorde, false),
    ];
    let backends = [
        SpatialGridBackend::HashedLinked,
        SpatialGridBackend::DenseLinked,
        SpatialGridBackend::DenseCsr,
    ];
    const TIMED_BLOCKS: usize = 9;

    crate::core::rand::seed(0xBADC_0FFE);
    let director_model = crate::ai::models::DirectorModel::default();
    for (mobs, bosses, layout, headless) in cases {
        let mode = if headless { "headless" } else { "runtime Rayon" };
        println!("\n  Scenario: initial mobs={mobs:<5} bosses={bosses} layout={:<10} {mode}", layout.label());

        let mut samples: [Vec<Duration>; 3] =
            std::array::from_fn(|_| Vec::with_capacity(TIMED_BLOCKS * MatchRules::DIRECTOR_DECISION_TICKS as usize));
        let mut first_fingerprints = [0_u64; 3];
        let mut reproducible = [true; 3];

        for block in 0..=TIMED_BLOCKS {
            for offset in 0..backends.len() {
                // Rotate order between blocks to reduce timer and thermal bias.
                let index = (block + offset) % backends.len();
                let mut world = populate_bench_world(backends[index], mobs, bosses, layout, headless, 160, 180);
                let fingerprint = measure_tick_block(&mut world, &director_model, &mut samples[index]);
                if block == 0 {
                    samples[index].clear();
                    first_fingerprints[index] = fingerprint;
                } else {
                    reproducible[index] &= fingerprint == first_fingerprints[index];
                }
            }
        }

        for (index, backend) in backends.iter().enumerate() {
            let (p50, p95, p99) = summarize_us(&mut samples[index]);
            let fingerprint = first_fingerprints[index];
            println!(
                "    {backend:<12?} | p50={p50:7.1}us p95={p95:7.1}us p99={p99:7.1}us | state={fingerprint:016x} repeatable={}",
                reproducible[index]
            );
        }
        println!("    DenseLinked and DenseCsr same sampled state: {}", first_fingerprints[1] == first_fingerprints[2]);
    }
}

fn run_network_traffic_benchmark() {
    use flate2::read::ZlibDecoder;
    use std::io::Read;

    println!("\n[3] REPLICATION | per-recipient Postcard + zlib vs former JSON + zlib");
    let scenarios: &[(usize, usize, usize, usize, &str)] = &[
        (0, 1, 0, 0, "Idle 0 mobs, 1 boss"),
        (100, 1, 24, 30, "Early 100 mobs, 1 boss, combat"),
        (600, 1, 160, 200, "Mid 600 mobs, 1 boss, combat"),
        (5_000, 4, 320, 350, "Late 5k mobs, 4 bosses, full cap"),
        (20_000, 4, 320, 350, "Stress 20k mobs, 4 bosses, full cap"),
        (20_000, 8, 320, 350, "Maxcoop 20k mobs, 8 bosses, full cap"),
    ];

    for &(mobs, bosses, projs, gems, label) in scenarios {
        let world = populate_bench_world(
            DEFAULT_SPATIAL_BACKEND,
            mobs,
            bosses,
            MobLayout::DenseHorde,
            true,
            projs,
            gems,
        );
        let mut t_from = Vec::with_capacity(60);
        let mut t_json = Vec::with_capacity(60);
        let mut t_zlib = Vec::with_capacity(60);
        let mut t_json_decode = Vec::with_capacity(60);
        let mut t_binary_encode = Vec::with_capacity(60);
        let mut t_binary_decode = Vec::with_capacity(60);

        let mut json_bytes = 0usize;
        let mut zlib_bytes = 0usize;
        let mut mob_cap = 0usize;
        let mut wire_per_recipient = vec![0; bosses];
        let mut json_wire_per_recipient = vec![0; bosses];
        let mut encoder = SnapshotEncoder::default();
        let mut decoder = SnapshotDecoder::default();
        let mut compressed_binary_bytes = 0;

        for iter in 0..70 {
            let recipient = iter % bosses;
            let t0 = Instant::now();
            let snap = WorldSnapshot::from_frame_for(&world.replication_frame(), iter as u32 + 1, Some(recipient as u8 + 1));
            let d_from = t0.elapsed();

            let t1 = Instant::now();
            let json = serde_json::to_vec(&snap).unwrap();
            let d_json = t1.elapsed();

            let t2 = Instant::now();
            let mut enc = ZlibEncoder::new(Vec::with_capacity(json.len() / 8), Compression::fast());
            enc.write_all(&json).unwrap();
            let compressed = enc.finish().unwrap();
            let d_zlib = t2.elapsed();

            let t3 = Instant::now();
            let mut raw_json = Vec::new();
            ZlibDecoder::new(&*compressed).read_to_end(&mut raw_json).unwrap();
            let json_snapshot: WorldSnapshot = serde_json::from_slice(&raw_json).unwrap();
            std::hint::black_box(&json_snapshot);
            let d_json_decode = t3.elapsed();

            let t4 = Instant::now();
            let compressed_binary = encoder.encode(&snap).expect("encode binary snapshot");
            let d_bin_encode = t4.elapsed();
            let t5 = Instant::now();
            let decoded = decoder.decode(compressed_binary).expect("valid binary snapshot");
            std::hint::black_box(&decoded);
            let d_bin_decode = t5.elapsed();

            if iter >= 10 {
                t_from.push(d_from);
                t_json.push(d_json);
                t_zlib.push(d_zlib);
                t_json_decode.push(d_json_decode);
                t_binary_encode.push(d_bin_encode);
                t_binary_decode.push(d_bin_decode);
                json_bytes = json.len();
                zlib_bytes = compressed.len();
                mob_cap = snap.mobs.len();
                let wire_bytes = |len: usize| len + len.div_ceil(SNAPSHOT_CHUNK_PAYLOAD) * SNAPSHOT_HEADER_LEN;
                compressed_binary_bytes = compressed_binary.len();
                wire_per_recipient[recipient] = wire_bytes(compressed_binary_bytes);
                json_wire_per_recipient[recipient] = wire_bytes(zlib_bytes);
            }
        }

        let chunks = compressed_binary_bytes.div_ceil(SNAPSHOT_CHUNK_PAYLOAD);
        let max_guest_kib = wire_per_recipient.iter().copied().max().unwrap_or(0) as f64 * 10.0 / 1024.0;
        let director_host_mbps = wire_per_recipient.iter().sum::<usize>() as f64 * 80.0 / 1_000_000.0;
        let boss_host_mbps = wire_per_recipient.iter().skip(1).sum::<usize>() as f64 * 80.0 / 1_000_000.0;

        let (f50, f95, _) = summarize_us(&mut t_from);
        let (j50, _, _) = summarize_us(&mut t_json);
        let (z50, _, _) = summarize_us(&mut t_zlib);
        let (d50, _, _) = summarize_us(&mut t_json_decode);
        let (bin_encode50, _, _) = summarize_us(&mut t_binary_encode);
        let (bin_decode50, _, _) = summarize_us(&mut t_binary_decode);

        println!("  {:<38} | snap_mobs={:<3}", label, mob_cap);
        println!(
            "    last recipient: JSON={json_bytes}B -> zlib={zlib_bytes}B | Postcard={}B -> zlib={}B, fragments={chunks}",
            encoder.raw_len(), compressed_binary_bytes
        );
        println!(
            "    CPU p50: build={f50:.1}us (p95={f95:.1}) | JSON encode+zlib={:.1}us decode={d50:.1}us | Postcard encode+zlib={bin_encode50:.1}us decode={bin_decode50:.1}us",
            j50 + z50
        );
        println!(
            "    10 Hz application payload: max={max_guest_kib:.1} KiB/s per guest | Director host ({bosses} guests)={director_host_mbps:.2} Mbit/s | Boss host ({} guests)={boss_host_mbps:.2} Mbit/s | P(complete), 1% independent loss={:.1}%",
            bosses - 1,
            0.99f64.powi(chunks as i32) * 100.0
        );
        let prior_mbps = json_wire_per_recipient.iter().sum::<usize>() as f64 * 80.0 / 1_000_000.0;
        println!("    Former JSON application payload for Director host: {prior_mbps:.2} Mbit/s");
    }
}

#[cfg(all(target_os = "windows", target_pointer_width = "64"))]
mod gpu_profile {
    use std::ffi::CStr;
    use std::time::Duration;

    use macroquad::window::get_internal_gl;
    use macroquad::window::miniquad::{Backend, gl::*};

    const QUERY_POOL_SIZE: usize = 4;

    pub(super) struct Timer {
        queries: [u32; QUERY_POOL_SIZE],
        pending: [bool; QUERY_POOL_SIZE],
        active: bool,
    }

    pub(super) fn gl_string(name: u32) -> String {
        // The string belongs to the current context. Copy it before returning.
        let value = unsafe { glGetString(name) };
        if value.is_null() {
            return String::new();
        }
        unsafe { CStr::from_ptr(value.cast()) }.to_string_lossy().into_owned()
    }

    fn has_timer_query_extension(version: Option<(u32, u32)>) -> bool {
        if version.is_some_and(|version| version >= (3, 0)) {
            // Forward-compatible desktop contexts require indexed queries.
            // glGetString(GL_EXTENSIONS) is not a valid query in these contexts.
            let mut count = 0;
            unsafe { glGetIntegerv(GL_NUM_EXTENSIONS, &mut count) };
            return (0..count).any(|index| {
                let name = unsafe { glGetStringi(GL_EXTENSIONS, index as u32) };
                !name.is_null() && unsafe { CStr::from_ptr(name.cast()) } == c"GL_ARB_timer_query"
            });
        }
        gl_string(GL_EXTENSIONS).split_whitespace().any(|name| name == "GL_ARB_timer_query")
    }

    impl Timer {
        pub fn new() -> Option<Self> {
            // A live Macroquad window owns the current context on this thread.
            let info = unsafe { get_internal_gl().quad_context.info() };
            if info.backend != Backend::OpenGl {
                return None;
            }
            let version = info.gl_version_string.split_whitespace().find_map(|word| {
                let mut parts = word.split('.');
                Some((parts.next()?.parse::<u32>().ok()?, parts.next()?.parse::<u32>().ok()?))
            });
            if version.is_none_or(|version| version < (3, 3)) && !has_timer_query_extension(version) {
                println!("    OpenGL {} | {} | elapsed queries unavailable (GL_ARB_timer_query not advertised)", info.gl_version_string, gl_string(GL_VENDOR));
                return None;
            }

            let mut queries = [0; QUERY_POOL_SIZE];
            // OpenGL 3.3 and GL_ARB_timer_query expose 64-bit elapsed queries.
            unsafe { glGenQueries(queries.len() as i32, queries.as_mut_ptr()) };
            Some(Self { queries, pending: [false; QUERY_POOL_SIZE], active: false })
        }

        pub fn begin(&mut self) {
            if let Some(index) = self.pending.iter().position(|pending| !pending) {
                unsafe { glBeginQuery(GL_TIME_ELAPSED, self.queries[index]) };
                self.active = true;
                self.pending[index] = true;
            }
        }

        pub fn end(&mut self) {
            if std::mem::take(&mut self.active) {
                unsafe { glEndQuery(GL_TIME_ELAPSED) };
            }
        }

        pub fn collect(&mut self, samples: &mut Vec<Duration>) {
            for (query, pending) in self.queries.iter().zip(&mut self.pending) {
                if *pending {
                    let mut available = 0;
                    unsafe { glGetQueryObjectiv(*query, GL_QUERY_RESULT_AVAILABLE, &mut available) };
                    if available != 0 {
                        let mut nanoseconds = 0;
                        unsafe { glGetQueryObjectui64v(*query, GL_QUERY_RESULT, &mut nanoseconds) };
                        if nanoseconds != 0 {
                            samples.push(Duration::from_nanos(nanoseconds));
                        }
                        *pending = false;
                    }
                }
            }
        }
    }

    impl Drop for Timer {
        fn drop(&mut self) {
            self.end();
            unsafe { glDeleteQueries(self.queries.len() as i32, self.queries.as_ptr()) };
        }
    }
}

#[cfg(not(all(target_os = "windows", target_pointer_width = "64")))]
mod gpu_profile {
    use std::time::Duration;

    pub(super) enum Timer {}

    impl Timer {
        pub fn new() -> Option<Self> { None }
        pub fn begin(&mut self) {}
        pub fn end(&mut self) {}
        pub fn collect(&mut self, _samples: &mut Vec<Duration>) {}
    }
}

/// Профиль симуляции, подготовки геометрии, отправки команд GPU и показа кадра.
pub async fn run_live_frame_profile(fonts: &GameFonts, textures: &GameTextures) {
    let args: Vec<_> = std::env::args().collect();
    let only_wide = args.iter().any(|arg| arg == "--profile-wide");
    let show_hud = !args.iter().any(|arg| arg == "--profile-no-hud");
    let show_minimap = show_hud && !args.iter().any(|arg| arg == "--profile-no-minimap");
    println!("==========================================================================");
    println!(" LIVE FRAME PROFILE | grid={DEFAULT_SPATIAL_BACKEND:?} HUD={show_hud} minimap={show_minimap}");
    let graphics = unsafe { get_internal_gl().quad_context.info() };
    println!(
        " backend={:?} version={} viewport={:.0}x{:.0}",
        graphics.backend, graphics.gl_version_string, screen_width(), screen_height()
    );
    println!("==========================================================================");
    crate::core::rand::seed(0xBADC_0FFE);
    let director_model = crate::ai::models::DirectorModel::default();

    let cases: &[(usize, f32, MobLayout, &str)] = &[
        (0, 0.95, MobLayout::Scattered, "0 mobs, zoom 0.95"),
        (600, 0.95, MobLayout::DenseHorde, "600 horde, zoom 0.95"),
        (5_000, 0.95, MobLayout::DenseHorde, "5k horde, zoom 0.95"),
        (5_000, 0.45, MobLayout::DenseHorde, "5k horde, zoom 0.45 (Director)"),
        (20_000, 0.95, MobLayout::DenseHorde, "20k horde, zoom 0.95"),
        (20_000, 0.45, MobLayout::DenseHorde, "20k horde, zoom 0.45 (Director)"),
        (20_000, 0.25, MobLayout::DenseHorde, "20k horde, zoom 0.25 (Wide)"),
    ];

    for &(mob_count, cam_zoom, layout, label) in cases {
        if only_wide && cam_zoom != 0.25 {
            continue;
        }
        println!("  Running {label}");
        let mut world = populate_bench_world(
            DEFAULT_SPATIAL_BACKEND,
            mob_count,
            1,
            layout,
            false,
            160,
            240,
        );
        let mut clock = GameClock::from_world(&world);
        let mut hud = crate::render::ui::DirectorHudCache::default();
        let cam_pos = world.bosses.boss_pos[0];

        let mut sim_samples = Vec::new();
        let mut rworld_samples = Vec::with_capacity(40);
        let mut rui_samples = Vec::with_capacity(40);
        let mut submit_samples = Vec::with_capacity(40);
        let mut world_gpu_samples = Vec::with_capacity(40);
        let mut hud_gpu_samples = Vec::with_capacity(40);
        let mut present_samples = Vec::with_capacity(40);
        let mut total_samples = Vec::with_capacity(40);
        let mut world_gpu_timer = gpu_profile::Timer::new();
        let mut hud_gpu_timer = if show_hud && world_gpu_timer.is_some() {
            gpu_profile::Timer::new()
        } else {
            None
        };

        let mut last_vis_mobs = 0usize;
        let mut last_vis_projs = 0usize;
        let mut last_vis_gems = 0usize;
        let mut last_vis_tiles = 0usize;

        let mut presentation = crate::window_presentation::PresentationState::interactive();
        for frame in 0..50 {
            presentation.clear_transient_visuals();

            let t_frame0 = Instant::now();

            // Симуляция на каждый 3-й кадр (имитация 20 Гц шага на ~60 Гц рендере)
            if frame % 3 == 0 {
                let t_s0 = Instant::now();
                benchmark_step(&mut presentation, &mut world, &director_model);
                clock.sync(&world);
                if frame >= 10 {
                    sim_samples.push(t_s0.elapsed());
                }
            }

            let screen_w = screen_width().max(1.0);
            let screen_h = screen_height().max(1.0);
            let zoom_clamped = cam_zoom.max(0.15);
            let half_w = (screen_w / (2.0 * zoom_clamped)) + 90.0;
            let half_h = (screen_h / (2.0 * zoom_clamped)) + 90.0;

            let world_cam = Camera2D {
                target: cam_pos,
                zoom: Vec2::new(cam_zoom / (screen_w / 2.0), cam_zoom / (screen_h / 2.0)),
                ..Default::default()
            };
            set_camera(&world_cam);
            clear_background(BLACK);
            let t_rw0 = Instant::now();
            let frame_view = presentation.authority_frame(&world);
            render_world(&frame_view, fonts, textures, cam_pos, cam_zoom);
            let d_rw = t_rw0.elapsed();

            // set_default_camera flushes the geometry recorded with the world camera.
            let world_submit_started = Instant::now();
            if frame >= 10 && let Some(timer) = &mut world_gpu_timer {
                timer.begin();
            }
            set_default_camera();
            if let Some(timer) = &mut world_gpu_timer {
                timer.end();
            }
            let world_submit = world_submit_started.elapsed();
            let t_ui0 = Instant::now();
            if show_hud {
                render_director_ui(&frame_view, &clock, fonts, cam_pos, cam_zoom, textures, true, "Profile Track", show_minimap, &mut hud);
            }
            let d_ui = t_ui0.elapsed();

            let ui_submit_started = Instant::now();
            // Flush while the GPU query is active and keep present/vsync separate.
            if frame >= 10 && let Some(timer) = &mut hud_gpu_timer {
                timer.begin();
            }
            unsafe { get_internal_gl().flush() };
            let cpu_submit = world_submit + ui_submit_started.elapsed();
            if let Some(timer) = &mut hud_gpu_timer {
                timer.end();
            }
            let t_gl0 = Instant::now();
            next_frame().await;
            let d_gl = t_gl0.elapsed();
            let d_tot = t_frame0.elapsed();
            if let Some(timer) = &mut world_gpu_timer {
                timer.collect(&mut world_gpu_samples);
            }
            if let Some(timer) = &mut hud_gpu_timer {
                timer.collect(&mut hud_gpu_samples);
            }

            if frame == 49 {
                let in_rect = |p: Vec2, pad: f32| {
                    (p.x - cam_pos.x).abs() <= half_w + pad
                        && (p.y - cam_pos.y).abs() <= half_h + pad
                };
                last_vis_mobs = world.mobs.iter().filter(|m| in_rect(m.pos, m.radius + 15.0)).count();
                last_vis_projs = world.projectiles.iter().filter(|p| in_rect(p.pos, p.radius + 15.0)).count();
                last_vis_gems = world.gems.iter().filter(|g| in_rect(g.pos, 35.0)).count();
                let tiles_x = floor_tile_range(cam_pos.x - half_w, cam_pos.x + half_w, MAP_WIDTH).len();
                let tiles_y = floor_tile_range(cam_pos.y - half_h, cam_pos.y + half_h, MAP_HEIGHT).len();
                last_vis_tiles = tiles_x * tiles_y;
            }

            if frame >= 10 {
                rworld_samples.push(d_rw);
                rui_samples.push(d_ui);
                submit_samples.push(cpu_submit);
                present_samples.push(d_gl);
                total_samples.push(d_tot);
            }
        }

        let (s50, s95, _) = summarize_us(&mut sim_samples);
        let (rw50, rw95, _) = summarize_us(&mut rworld_samples);
        let (ui50, ui95, _) = summarize_us(&mut rui_samples);
        let (sub50, sub95, _) = summarize_us(&mut submit_samples);
        let (gl50, gl95, _) = summarize_us(&mut present_samples);
        let (t50, t95, _) = summarize_us(&mut total_samples);

        println!("  {:<30} | visible: mobs={:<5} projs={:<3} gems={:<3} floor_tiles={:<5}", label, last_vis_mobs, last_vis_projs, last_vis_gems, last_vis_tiles);
        println!(
            "    ms(p50/p95): frame={:.2}/{:.2} (~{:.0} FPS) | sim={:.2}/{:.2} | world geometry={:.2}/{:.2} | UI geometry={:.2}/{:.2} | CPU submit={:.2}/{:.2} | present wait={:.2}/{:.2}",
            t50 / 1000.0, t95 / 1000.0, 1_000_000.0 / t50.max(1.0),
            s50 / 1000.0, s95 / 1000.0,
            rw50 / 1000.0, rw95 / 1000.0,
            ui50 / 1000.0, ui95 / 1000.0,
            sub50 / 1000.0, sub95 / 1000.0,
            gl50 / 1000.0, gl95 / 1000.0
        );
        for (pass, samples) in [("world", &mut world_gpu_samples), ("HUD", &mut hud_gpu_samples)] {
            if pass == "HUD" && !show_hud {
                continue;
            }
            if samples.is_empty() {
                println!("    GPU elapsed query ({pass}): no valid samples");
            } else {
                let (gpu50, gpu95, _) = summarize_us(samples);
                println!("    GPU elapsed query ({pass}) p50/p95: {:.2}/{:.2} ms ({} samples)", gpu50 / 1000.0, gpu95 / 1000.0, samples.len());
            }
        }
    }
}
