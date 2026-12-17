use std::time::{Duration, Instant};

use macroquad::audio::{Sound, stop_sound};
use macroquad::prelude::next_frame;

use crate::audio::{AudioEvent, AudioManager};
use crate::core::spatial_grid::DEFAULT_SPATIAL_BACKEND;
use crate::core::time::FIXED_SIM_DT;
use crate::ecs::world::{PlayerId, World};
use crate::network::session::{SNAPSHOT_CHUNK_PAYLOAD, SNAPSHOT_HEADER_LEN};
use crate::network::snapshot::{SnapshotBuilder, SnapshotDetail};
use crate::network::snapshot_codec::{SnapshotDecoder, SnapshotEncoder};

use super::{MobLayout, populate_bench_world, summarize_us};

fn print_sample(stage: &str, scene: &str, times: &mut [Duration]) {
    let (p50, p95, p99) = summarize_us(times);
    println!("audit07,{stage},{scene},{},{p50:.3},{p95:.3},{p99:.3}", times.len());
}

struct SnapshotScene {
    name: &'static str,
    mobs: usize,
    bosses: usize,
    layout: MobLayout,
    projectiles: usize,
    gems: usize,
    detail: SnapshotDetail,
}

pub(crate) fn run_snapshot_profile() {
    const SCENES: [SnapshotScene; 9] = [
        SnapshotScene {
            name: "idle-solo", mobs: 0, bosses: 1, layout: MobLayout::Scattered,
            projectiles: 0, gems: 0, detail: SnapshotDetail::Full,
        },
        SnapshotScene {
            name: "early-sparse-solo", mobs: 1_000, bosses: 1, layout: MobLayout::Scattered,
            projectiles: 24, gems: 30, detail: SnapshotDetail::Full,
        },
        SnapshotScene {
            name: "late-dense-coop", mobs: 5_000, bosses: 4, layout: MobLayout::DenseHorde,
            projectiles: 320, gems: 350, detail: SnapshotDetail::Full,
        },
        SnapshotScene {
            name: "late-dense-solo", mobs: 20_000, bosses: 1, layout: MobLayout::DenseHorde,
            projectiles: 320, gems: 350, detail: SnapshotDetail::Full,
        },
        SnapshotScene {
            name: "late-dense-duo", mobs: 20_000, bosses: 2, layout: MobLayout::DenseHorde,
            projectiles: 320, gems: 350, detail: SnapshotDetail::Full,
        },
        SnapshotScene {
            name: "late-sparse-maxcoop", mobs: 20_000, bosses: 8, layout: MobLayout::Scattered,
            projectiles: 320, gems: 350, detail: SnapshotDetail::Full,
        },
        SnapshotScene {
            name: "late-dense-maxcoop", mobs: 20_000, bosses: 8, layout: MobLayout::DenseHorde,
            projectiles: 320, gems: 350, detail: SnapshotDetail::Full,
        },
        SnapshotScene {
            name: "late-dense-maxcoop-reduced", mobs: 20_000, bosses: 8, layout: MobLayout::DenseHorde,
            projectiles: 320, gems: 350, detail: SnapshotDetail::Reduced,
        },
        SnapshotScene {
            name: "late-dense-maxcoop-low", mobs: 20_000, bosses: 8, layout: MobLayout::DenseHorde,
            projectiles: 320, gems: 350, detail: SnapshotDetail::Low,
        },
    ];

    println!("# Snapshot profile on {}, deterministic seeded scenes, builder and codec reuse", std::env::consts::OS);
    println!("record,stage,scene,samples,p50_us,p95_us,p99_us");
    for scene in SCENES {
        profile_snapshot_scene(scene);
    }
}

fn profile_snapshot_scene(scene: SnapshotScene) {
    const WARMUP_CYCLES: u32 = 8;
    const SAMPLE_CYCLES: u32 = 128;
    let mut world = populate_bench_world(
        DEFAULT_SPATIAL_BACKEND, scene.mobs, scene.bosses, scene.layout, true,
        scene.projectiles, scene.gems,
    );
    world.simulation_tick = if scene.mobs >= 5_000 { 6_000 } else { 80 };
    world.game_time = world.simulation_tick as f32 * FIXED_SIM_DT;
    let mut views: Vec<_> = (0..scene.bosses).map(|_| crate::network::client_projection::ClientProjection::default()).collect();

    let mut encoder = SnapshotEncoder::default();
    let mut decoder = SnapshotDecoder::default();
    let mut builder = SnapshotBuilder::default();
    let snapshots = SAMPLE_CYCLES as usize * scene.bosses;
    let mut builds = Vec::with_capacity(snapshots);
    let mut encodes = Vec::with_capacity(snapshots);
    let mut decodes = Vec::with_capacity(snapshots);
    let mut projections = Vec::with_capacity(snapshots);
    let mut host_cycles = Vec::with_capacity(SAMPLE_CYCLES as usize);
    let mut wire_range = (usize::MAX, 0);
    let mut sent = (0, 0, 0);
    let mut fixture_payload = Vec::new();

    for cycle in 0..(WARMUP_CYCLES + SAMPLE_CYCLES) {
        let mut host_work = Duration::ZERO;
        let frame = world.replication_frame();
        for (index, view) in views.iter_mut().enumerate() {
            let recipient = (index + 1) as PlayerId;
            let now = Instant::now();
            let snapshot = builder.build(&frame, cycle, Some(recipient), scene.detail, scene.bosses);
            let built = now.elapsed();

            let now = Instant::now();
            let compressed = encoder.encode(snapshot).expect("valid snapshot encoding");
            let encoded = now.elapsed();
            let payload_len = compressed.len();

            let now = Instant::now();
            let decoded = decoder.decode(compressed).expect("valid snapshot decoding");
            let decoded_in = now.elapsed();

            if cycle == 0 {
                let mut fresh = SnapshotBuilder::default();
                let expected = postcard::to_stdvec(fresh.build(&frame, cycle, Some(recipient), scene.detail, scene.bosses)).unwrap();
                assert_eq!(expected, postcard::to_stdvec(snapshot).unwrap(), "builder reuse in {}", scene.name);
                assert_eq!(
                    expected,
                    postcard::to_stdvec(&decoded).unwrap(),
                    "snapshot roundtrip in {}", scene.name,
                );
                fixture_payload.extend_from_slice(&(payload_len as u64).to_le_bytes());
                fixture_payload.extend_from_slice(compressed);
                sent = (decoded.mobs.len(), decoded.projectiles.len(), decoded.gems.len());
            }

            let now = Instant::now();
            assert!(view.accept(decoded, recipient, now));
            let projected = now.elapsed();

            if cycle == 0 {
                assert_eq!(view.bosses.id[0], recipient);
                assert_eq!(view.simulation_tick, world.simulation_tick);
                assert_eq!((view.mobs.len(), view.projectiles.len(), view.gems.len()), sent);
            }

            if cycle >= WARMUP_CYCLES {
                builds.push(built);
                encodes.push(encoded);
                decodes.push(decoded_in);
                projections.push(projected);
                host_work += built + encoded;
                let wire = payload_len + payload_len.div_ceil(SNAPSHOT_CHUNK_PAYLOAD) * SNAPSHOT_HEADER_LEN;
                wire_range = (wire_range.0.min(wire), wire_range.1.max(wire));
            }
        }
        if cycle >= WARMUP_CYCLES {
            host_cycles.push(host_work);
        }
    }

    println!(
        "# {} layout={} source_mobs={} recipients={} detail={:?} sent_mobs_projectiles_gems={}/{}/{} application_B={}-{} fixture={}",
        scene.name, scene.layout.label(), scene.mobs, scene.bosses, scene.detail,
        sent.0, sent.1, sent.2, wire_range.0, wire_range.1,
        crate::ai::content_hash_hex(&fixture_payload),
    );
    print_sample("snapshot_build", scene.name, &mut builds);
    print_sample("snapshot_encode_zlib_postcard", scene.name, &mut encodes);
    print_sample("snapshot_decode_zlib_postcard", scene.name, &mut decodes);
    print_sample("snapshot_project_and_index", scene.name, &mut projections);
    print_sample("snapshot_host_all_build_and_encode", scene.name, &mut host_cycles);
    profile_snapshot_builder(&world, &scene, &mut builder);
}

fn profile_snapshot_builder(world: &World, scene: &SnapshotScene, builder: &mut SnapshotBuilder) {
    use std::hint::black_box;
    const SAMPLES: u32 = 128;
    let mut build_cycle = |cycle, reuse| {
        let frame = world.replication_frame();
        for recipient in 1..=scene.bosses as PlayerId {
            if reuse {
                black_box(builder.build(&frame, cycle, Some(recipient), scene.detail, scene.bosses));
            } else {
                let mut fresh = SnapshotBuilder::default();
                black_box(fresh.build(&frame, cycle, Some(recipient), scene.detail, scene.bosses));
            }
        }
    };
    let mut times = [[Duration::ZERO; SAMPLES as usize]; 2];
    for cycle in 0..SAMPLES {
        // Alternate which path first reads the shared world fixture.
        for index in [cycle as usize % 2, (cycle as usize + 1) % 2] {
            let now = Instant::now();
            build_cycle(cycle, index == 1);
            times[index][cycle as usize] = now.elapsed();
        }
    }
    for (index, (stage, times)) in ["snapshot_build_all_fresh", "snapshot_build_all_reuse"]
        .into_iter().zip(&mut times).enumerate()
    {
        print_sample(stage, scene.name, times);
        #[cfg(feature = "allocation-profile")]
        {
            let (_, sample) = crate::allocation_profile::measure(|| {
                for cycle in 0..SAMPLES {
                    build_cycle(cycle, index == 1);
                }
            });
            let total = sample.total();
            let count = SAMPLES as usize * scene.bosses;
            println!(
                "# alloc {stage},{} snapshots={count} allocations={} reallocations={} requested_B={}",
                scene.name, total.allocations, total.reallocations, total.requested_bytes,
            );
        }
        #[cfg(not(feature = "allocation-profile"))]
        let _ = index;
    }
}

async fn load_profiled_audio() -> (AudioManager, [Duration; 3]) {
    let now = Instant::now();
    let playlist = AudioManager::load_playlist().await;
    let playlist_loaded = now.elapsed();
    let sfx_start = Instant::now();
    let audio = AudioManager::load_sfx(playlist).await;
    (audio, [playlist_loaded, sfx_start.elapsed(), now.elapsed()])
}

pub(crate) async fn run_audio_profile() {
    const STARTUP_SAMPLES: usize = 8;
    const WARMUP_FRAMES: usize = 12;
    const SAMPLE_FRAMES: usize = 128;

    println!("# Audio on {}, same playlist and SFX loaders as game startup", std::env::consts::OS);
    println!("record,stage,scene,samples,p50_us,p95_us,p99_us");
    let mut playlist_times = Vec::with_capacity(STARTUP_SAMPLES);
    let mut sfx_times = Vec::with_capacity(STARTUP_SAMPLES);
    let mut total_times = Vec::with_capacity(STARTUP_SAMPLES);
    let (mut audio, first) = load_profiled_audio().await;
    playlist_times.push(first[0]);
    sfx_times.push(first[1]);
    total_times.push(first[2]);

    for _ in 1..STARTUP_SAMPLES {
        drop(audio);
        next_frame().await;
        let (manager, samples) = load_profiled_audio().await;
        audio = manager;
        playlist_times.push(samples[0]);
        sfx_times.push(samples[1]);
        total_times.push(samples[2]);
    }

    println!(
        "# tracks={} first_playlist_us={:.3} first_sfx_preload_us={:.3} first_total_us={:.3}",
        audio.playlist.len(), first[0].as_secs_f64() * 1e6, first[1].as_secs_f64() * 1e6,
        first[2].as_secs_f64() * 1e6,
    );
    assert_eq!(audio.playlist.len(), 9, "audit requires the nine packaged playlist tracks");
    print_sample("audio_startup_playlist", "packaged", &mut playlist_times);
    print_sample("audio_startup_sfx_preload", "packaged", &mut sfx_times);
    print_sample("audio_startup_all", "packaged", &mut total_times);
    println!("# With 8 startup samples p95 and p99 are both the maximum observed sample. The filesystem cache is not cleared.");

    const EVENT_TYPES: [AudioEvent; 8] = [
        AudioEvent::BossDash, AudioEvent::BossLevelUp, AudioEvent::BladeSlash, AudioEvent::FireBlast,
        AudioEvent::LaserBeam, AudioEvent::LightningStrike, AudioEvent::IceFreeze, AudioEvent::SummonMob,
    ];
    let cases = [
        ("single", 1, 1, false),
        ("burst-32-same", 32, 1, false),
        ("burst-32-eight", 32, EVENT_TYPES.len(), false),
        ("burst-32-muted", 32, EVENT_TYPES.len(), true),
    ];
    use anti_vs_sim::presentation::{PresentationEvent, PresentationSink};
    let mut presentation = crate::window_presentation::PresentationState::interactive();
    audio.set_sfx_volume(0.005);
    println!("# SFX times cover draining the game queue, deduplication and sending to the mixer.");
    for (name, count, unique, muted) in cases {
        audio.is_muted = muted;
        let mut requests = 0;
        let sounds: [Option<&Sound>; 8] = [
            audio.boss_dash.as_ref(), audio.boss_level_up.as_ref(),
            audio.blade_slash.as_ref(), audio.fire_blast.as_ref(),
            audio.laser_beam.as_ref(), audio.lightning_strike.as_ref(),
            audio.ice_freeze.as_ref(), audio.summon_mob.as_ref(),
        ];
        let mut samples = Vec::with_capacity(SAMPLE_FRAMES);
        for frame in 0..(WARMUP_FRAMES + SAMPLE_FRAMES) {
            for index in 0..count {
                presentation.emit(PresentationEvent::Audio(EVENT_TYPES[index % unique]));
            }
            assert_eq!(presentation.pending_audio_events().len(), count);
            let now = Instant::now();
            let started = audio.process_events(presentation.drain_audio_events());
            let elapsed = now.elapsed();
            assert!(presentation.pending_audio_events().is_empty());
            if frame >= WARMUP_FRAMES {
                samples.push(elapsed);
                requests += started;
            }

            next_frame().await;
            if !muted {
                if let Some(take) = &audio.dash_alternate { stop_sound(take); }
                for sound in &sounds[..unique] {
                    stop_sound(sound.expect("audit requires packaged SFX assets"));
                }
            }
        }
        println!("# {name} queued={count} unique={unique} measured_frames={SAMPLE_FRAMES} mixer_requests_total={requests}");
        print_sample("audio_process_events", name, &mut samples);
    }
}
