use std::io::{self, Write};
use std::path::Path;

use macroquad::prelude::{Vec2, vec2};
use serde::Serialize;

use crate::ai::models::{BossModel, DirectorModel};
use crate::ai::sensors::{
    SENSOR_SCHEMA_VERSION, extract_boss_observations, extract_director_observations,
};
use crate::ai::simulation::run_headless_simulation_with_frame_recorder;
use crate::content::mobs::spawn_single_mob_at_pos;
use crate::content::structures::{spawn_corner_obelisks, spawn_tier_altar, spawn_wall};
use crate::core::random::{Pcg32, with_game_rng};
use crate::core::time::{
    BossDecisionInterval, MatchRules, SIM_TICKS_PER_SECOND, ticks_to_seconds,
};
use crate::core::{MAP_HEIGHT, MAP_WIDTH, atomic_file, rand};
use crate::ecs::components::combat::{DamageType, Faction};
use crate::ecs::systems::tick::match_finished;
use crate::ecs::world::{
    AcidPoolEntity, PlayerId, ProjectileEntity, SoulGemEntity, World,
};

const MATCH_SEEDS: [u64; 2] = [88, 492];
const POLICY_SEED: u64 = 202;
const REFERENCE_CAP_SECONDS: f32 = 120.0;
const ACTIVE_CAP_SECONDS: f32 = 300.0;

#[derive(Clone, Copy)]
enum Fixture {
    Horde(usize),
    Edge(Vec2),
    LoneTitan(u8),
    DownedPrimary,
    DistantAllies,
    Tactics,
}

const EDGE_MARGIN: f32 = 35.0;
const ARENA_CENTER: Vec2 = vec2(MAP_WIDTH * 0.5, MAP_HEIGHT * 0.5);
const FIXTURES: [(&str, Fixture); 13] = [
    ("horde_128", Fixture::Horde(128)),
    ("horde_1000", Fixture::Horde(1_000)),
    ("horde_20000", Fixture::Horde(20_000)),
    ("map_edge_nw", Fixture::Edge(vec2(EDGE_MARGIN, EDGE_MARGIN))),
    ("map_edge_ne", Fixture::Edge(vec2(MAP_WIDTH - EDGE_MARGIN, EDGE_MARGIN))),
    ("map_edge_sw", Fixture::Edge(vec2(EDGE_MARGIN, MAP_HEIGHT - EDGE_MARGIN))),
    ("map_edge_se", Fixture::Edge(vec2(MAP_WIDTH - EDGE_MARGIN, MAP_HEIGHT - EDGE_MARGIN))),
    ("lone_titan_17", Fixture::LoneTitan(17)),
    ("lone_titan_18", Fixture::LoneTitan(18)),
    ("downed_primary", Fixture::DownedPrimary),
    ("distant_allies", Fixture::DistantAllies),
    ("tactical_objects", Fixture::Tactics),
    ("empty_army", Fixture::Horde(0)),
];

#[derive(Clone, Copy, Serialize)]
struct SampleContext<'a> {
    scene: &'a str,
    seed: u64,
    sample_phase: &'static str,
    policy: Option<&'a str>,
    policy_seed: Option<u64>,
}

#[derive(Serialize)]
struct ObservationRow<'a> {
    schema_version: u32,
    #[serde(flatten)]
    context: SampleContext<'a>,
    tick: u32,
    match_cap_ticks: u32,
    boss_decision_ms: u32,
    boss_count: usize,
    role: &'static str,
    boss_id: Option<PlayerId>,
    boss_alive: Option<bool>,
    values: &'a [f32],
}

pub(crate) fn write_sensor_corpus(output: &Path, include_active: bool) -> io::Result<()> {
    let active = if include_active {
        let (models, _) = with_game_rng(Pcg32::new(POLICY_SEED), || {
            super::load_models_for_training(Path::new("models"))
        });
        let (Some(boss), Some(director)) = models? else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "active Boss and Director models are required"));
        };
        let effective_pair = serde_json::to_vec(&(&boss, &director)).map_err(io::Error::other)?;
        let label = format!("active/{}", super::content_hash_hex(&effective_pair));
        Some((boss, director, label))
    } else {
        None
    };

    let mut corpus = Vec::new();
    for seed in MATCH_SEEDS {
        for (scene, fixture) in FIXTURES {
            let world = fixture_world(seed, fixture);
            let context = SampleContext { scene, seed, sample_phase: "fixture", policy: None, policy_seed: None };
            append_world(&mut corpus, context, &world, Some(fixture))?;
        }
    }

    // A seeded pair makes the reference corpus independent of the active checkpoints.
    let ((boss_model, director_model), _) = with_game_rng(Pcg32::new(POLICY_SEED), || {
        (BossModel::default(), DirectorModel::default())
    });
    for (scene, bosses) in [("self_play_solo", 1), ("self_play_coop4", 4), ("self_play_coop8", 8)] {
        for seed in MATCH_SEEDS {
            for decision_ms in [50.0, 100.0, 150.0, 200.0] {
                let rules = MatchRules::training(REFERENCE_CAP_SECONDS, BossDecisionInterval::from_millis(decision_ms));
                let context = SampleContext {
                    scene, seed, sample_phase: "post_tick", policy: Some("seeded_default"), policy_seed: Some(POLICY_SEED),
                };
                append_playthrough(&mut corpus, context, bosses, rules, &boss_model, &director_model)?;
            }
        }
    }
    if let Some((boss, director, label)) = active {
        let rules = MatchRules::training(ACTIVE_CAP_SECONDS, BossDecisionInterval::DEFAULT);
        for (scene, bosses) in [("selfplay_active_solo", 1), ("selfplay_active_coop4", 4), ("selfplay_active_coop8", 8)] {
            for seed in MATCH_SEEDS {
                let context = SampleContext {
                    scene, seed, sample_phase: "post_tick", policy: Some(&label), policy_seed: None,
                };
                append_playthrough(&mut corpus, context, bosses, rules, &boss, &director)?;
            }
        }
    }
    atomic_file::write(output, &corpus)
}

fn append_playthrough(
    corpus: &mut Vec<u8>,
    context: SampleContext<'_>,
    boss_count: usize,
    rules: MatchRules,
    boss_model: &BossModel,
    director_model: &DirectorModel,
) -> io::Result<()> {
    let mut result = Ok(());
    run_headless_simulation_with_frame_recorder(boss_model, director_model, context.seed, rules, boss_count, |world| {
        if result.is_ok() && (world.simulation_tick == 1
            || world.simulation_tick.is_multiple_of(SIM_TICKS_PER_SECOND)
            || match_finished(world))
        {
            result = append_world(corpus, context, world, None);
        }
    });
    result
}

fn append_world(
    output: &mut Vec<u8>,
    context: SampleContext<'_>,
    world: &World,
    fixture: Option<Fixture>,
) -> io::Result<()> {
    let director = extract_director_observations(world, world.game_time);
    if let Some(fixture) = fixture {
        check_director_fixture(fixture, context.scene, world, &director)?;
    }
    append_row(output, context, world, "director", None, &director)?;
    for (slot, player) in world.bosses.iter().enumerate() {
        let alive = player.boss_health.is_alive();
        if alive || fixture.is_some() {
            let boss = extract_boss_observations(world, slot);
            if let Some(fixture) = fixture {
                check_boss_fixture(fixture, context.scene, slot, &boss)?;
            }
            append_row(output, context, world, "boss", Some((player.id, alive)), &boss)?;
        }
    }
    Ok(())
}

fn append_row(
    output: &mut Vec<u8>,
    context: SampleContext<'_>,
    world: &World,
    role: &'static str,
    boss: Option<(PlayerId, bool)>,
    values: &[f32],
) -> io::Result<()> {
    if let Some(index) = values.iter().position(|value| !value.is_finite()) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!(
            "{} seed {} tick {} role {role} Boss {:?} has a non-finite feature at slot {index}",
            context.scene, context.seed, world.simulation_tick, boss.map(|(id, _)| id),
        )));
    }
    let row = ObservationRow {
        schema_version: SENSOR_SCHEMA_VERSION,
        context,
        tick: world.simulation_tick,
        match_cap_ticks: world.match_rules.cap_ticks(),
        boss_decision_ms: world.match_rules.boss_decision().millis(),
        boss_count: world.boss_player_count(),
        role,
        boss_id: boss.map(|(id, _)| id),
        boss_alive: boss.map(|(_, alive)| alive),
        values,
    };
    serde_json::to_writer(&mut *output, &row).map_err(io::Error::other)?;
    output.write_all(b"\n")
}

fn fixture_world(seed: u64, fixture: Fixture) -> World {
    let mut world = World::seeded(seed, true);
    world.match_rules = MatchRules::training(REFERENCE_CAP_SECONDS, BossDecisionInterval::DEFAULT);
    world.simulation_tick = 900;
    world.game_time = ticks_to_seconds(world.simulation_tick);
    world.bosses[0].boss_pos = ARENA_CENTER;
    world.run_authoritative(|world| match fixture {
        Fixture::Horde(count) => {
            for index in 0..count {
                let offset = vec2(rand::gen_range(-225.0, 225.0), rand::gen_range(-225.0, 225.0));
                spawn_single_mob_at_pos(world, (index % 16 + 1) as u8, ARENA_CENTER + offset);
            }
        }
        Fixture::Edge(pos) => {
            world.bosses[0].boss_pos = pos;
            let inward_x = if pos.x > ARENA_CENTER.x { -1.0 } else { 1.0 };
            let inward_y = if pos.y > ARENA_CENTER.y { -1.0 } else { 1.0 };
            spawn_single_mob_at_pos(world, 1, pos + vec2(80.0 * inward_x, 0.0));
            spawn_single_mob_at_pos(world, 8, pos + vec2(0.0, 415.0 * inward_y));
        }
        Fixture::LoneTitan(tier) => {
            spawn_single_mob_at_pos(world, tier, ARENA_CENTER + vec2(20.0, 0.0));
        }
        Fixture::DownedPrimary => {
            world.bosses[0].boss_pos = vec2(EDGE_MARGIN, EDGE_MARGIN);
            world.bosses[0].boss_health.current = 0.0;
            world.bosses[0].revive_progress = 0.75;
            assert!(world.add_coop_boss(4, ARENA_CENTER, "focus", 0));
            assert!(world.add_coop_boss(7, ARENA_CENTER + vec2(120.0, 0.0), "ally", 0));
            spawn_single_mob_at_pos(world, 2, ARENA_CENTER + vec2(80.0, 0.0));
        }
        Fixture::DistantAllies => {
            world.bosses[0].boss_pos = vec2(EDGE_MARGIN, EDGE_MARGIN);
            let far_x = MAP_WIDTH - EDGE_MARGIN;
            let far_y = MAP_HEIGHT - EDGE_MARGIN;
            for (id, pos) in [
                (4, vec2(far_x, EDGE_MARGIN)),
                (7, vec2(EDGE_MARGIN, far_y)),
                (2, vec2(far_x, far_y)),
                (8, vec2(far_x - 80.0, far_y)),
                (3, vec2(80.0, 95.0)),
                (6, vec2(far_x - 20.0, EDGE_MARGIN)),
                (5, vec2(EDGE_MARGIN, far_y - 100.0)),
            ] {
                assert!(world.add_coop_boss(id, pos, "ally", 0));
            }
        }
        Fixture::Tactics => populate_tactical_fixture(world),
    });
    world.rebuild_spatial_grid();
    world
}

fn populate_tactical_fixture(world: &mut World) {
    for (tier, offset) in [
        (1, vec2(-300.0, 0.0)), (3, vec2(0.0, 300.0)),
        (8, vec2(700.0, -600.0)), (16, vec2(-1_200.0, 1_100.0)),
    ] {
        spawn_tier_altar(world, ARENA_CENTER + offset, tier);
    }
    world.structures[0].health.current *= 0.6;
    spawn_corner_obelisks(world);
    let rift = &mut world.structures[4];
    rift.is_active = true;
    rift.state_timer = 12.0;
    spawn_wall(world, ARENA_CENTER + vec2(135.0, -70.0));
    let projectile_id = world.alloc_id();
    let projectile_pos = ARENA_CENTER + vec2(-160.0, 30.0);
    world.projectiles.push(ProjectileEntity {
        id: projectile_id, pos: projectile_pos, prev_pos: projectile_pos, vel: vec2(240.0, 0.0),
        damage: 55.0, damage_type: DamageType::Physical, armor_penetration: 0.0, lifetime: 2.0,
        radius: 12.0, pierce: 1, faction: Faction::Director, owner_boss_id: None,
        source_weapon: None, homing_strength: 0.0,
    });
    world.acid_pools.push(AcidPoolEntity {
        pos: ARENA_CENTER + vec2(45.0, -125.0), radius: 95.0, lifetime: 4.0, dps: 30.0,
        corrosive: true, is_director_source: true, owner_boss_id: None,
    });
    let gem_id = world.alloc_id();
    world.gems.push(SoulGemEntity {
        id: gem_id, pos: ARENA_CENTER + vec2(70.0, 90.0), xp_value: 5.0, is_magnet: true,
    });
    world.bosses[0].boss_health.current *= 0.65;
    world.bosses[0].boss_poison_timer = 3.0;
    world.bosses[0].boss_poison_dps = 15.0;
}

fn check(scene: &str, condition: bool, invariant: &str) -> io::Result<()> {
    if condition {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidData, format!("{scene}: {invariant}")))
    }
}

fn check_director_fixture(fixture: Fixture, scene: &str, world: &World, obs: &[f32]) -> io::Result<()> {
    match fixture {
        Fixture::Horde(count) => {
            let count = count as f32;
            check(scene, obs[46] == count / (count + 200.0), "regular army count")
        }
        Fixture::Edge(pos) => check(scene,
            obs[0] == pos.x / MAP_WIDTH && obs[1] == pos.y / MAP_HEIGHT
                && (obs[2] - EDGE_MARGIN / (MAP_WIDTH * 0.5)).abs() <= f32::EPSILON,
            "edge-normalized focus coordinates and distance",
        ),
        Fixture::LoneTitan(_) => check(scene,
            obs[46] == 0.0 && obs[48..84].iter().all(|&value| value == 0.0)
                && obs[84] == 1.5 && obs[85..88].iter().all(|&value| value == 0.0)
                && obs[128] == 0.01,
            "lone Titan contributes to proximity pressure, outside regular army aggregates",
        ),
        Fixture::DownedPrimary => check(scene,
            [obs[0], obs[1]] == [0.5, 0.5] && obs[140] == 2.0 / 3.0
                && [obs[148], obs[152], obs[156]] == [0.0, 1.0, 1.0],
            "focus follows the first living ally and preserves the primary roster slot",
        ),
        Fixture::DistantAllies => check(scene,
            obs[139] == 1.0 && obs[140] == 1.0
                && world.bosses.others().iter().enumerate().all(|(slot, player)| {
                    let base = 149 + slot * 4;
                    let delta = player.boss_pos - world.bosses[0].boss_pos;
                    [obs[base], obs[base + 1]] == [delta.x / MAP_WIDTH, delta.y / MAP_HEIGHT]
                        && obs[base + 3] == 1.0
                }),
            "all eight Director roster slots use stored order and signed relative coordinates",
        ),
        Fixture::Tactics => check(scene, obs[18] == 0.4 && obs[115] == 0.25, "altar and rift summary"),
    }
}

fn check_boss_fixture(fixture: Fixture, scene: &str, slot: usize, obs: &[f32]) -> io::Result<()> {
    match fixture {
        Fixture::Horde(count) if count >= 1_000 => check(scene,
            obs[12] == 1.0 && obs[132] == 1.5, "local mob pressure reaches sensor ceilings",
        ),
        Fixture::Edge(_) => check(scene, obs[132] == 1.0 / 30.0, "nearest mob across the edge fixture"),
        Fixture::LoneTitan(_) => check(scene,
            obs[12] == 1.0 && obs[132] == 1.0 / 30.0, "lone Titan occupies the center cell",
        ),
        Fixture::DownedPrimary if slot == 0 => check(scene, obs[116] == 0.0, "downed Boss HP"),
        Fixture::DistantAllies if slot == 0 => {
            let expected = [
                (0.0, (MAP_HEIGHT - EDGE_MARGIN * 2.0) / MAP_HEIGHT),
                ((MAP_WIDTH - EDGE_MARGIN * 2.0) / MAP_WIDTH, 0.0),
                ((MAP_WIDTH - EDGE_MARGIN * 2.0 - 80.0) / MAP_WIDTH,
                    (MAP_HEIGHT - EDGE_MARGIN * 2.0) / MAP_HEIGHT),
                ((MAP_WIDTH - EDGE_MARGIN * 2.0) / MAP_WIDTH,
                    (MAP_HEIGHT - EDGE_MARGIN * 2.0) / MAP_HEIGHT),
            ];
            check(scene, expected.into_iter().enumerate().all(|(slot, (x, y))| {
                let base = 239 + slot * 4;
                [obs[base], obs[base + 1], obs[base + 3]] == [x, y, 1.0]
            }), "first four eligible ally slots are sorted by distance and keep far offsets")
        }
        Fixture::Tactics => check(scene,
            obs[135] == 1.0 && obs[141] == 1.0 && obs[194] == 1.0
                && obs[25..100].iter().any(|&value| value > 0.0),
            "magnet, damaged altar, active rift and local hazards are visible",
        ),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensor_corpus_fixtures_preserve_current_sensor_contract() {
        for seed in MATCH_SEEDS {
            let mut sample = Vec::new();
            for (scene, fixture) in FIXTURES {
                let context = SampleContext {
                    scene, seed, sample_phase: "fixture", policy: None, policy_seed: None,
                };
                append_world(&mut sample, context, &fixture_world(seed, fixture), Some(fixture)).unwrap();
            }

            let void_titan = fixture_world(seed, Fixture::LoneTitan(17));
            let inferno_titan = fixture_world(seed, Fixture::LoneTitan(18));
            assert_eq!(
                extract_boss_observations(&void_titan, 0).map(f32::to_bits),
                extract_boss_observations(&inferno_titan, 0).map(f32::to_bits),
            );
            assert_eq!(
                extract_director_observations(&void_titan, void_titan.game_time).map(f32::to_bits),
                extract_director_observations(&inferno_titan, inferno_titan.game_time).map(f32::to_bits),
            );
        }
    }
}
