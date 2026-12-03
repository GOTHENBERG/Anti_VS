//! A small scripted acceptance scenario for the authoritative tick.
use macroquad::prelude::*;
use serde::Serialize;
use std::path::{Path, PathBuf};

use crate::ai::models::DirectorModel;
use crate::core::time::{FrameTickAccumulator, MatchRules};
use crate::ecs::systems::tick::{self, BossInput, TickSummary};
use crate::ecs::world::World;
use crate::network::{driver::NetworkDriver, session::UdpDriver, snapshot::WorldSnapshot};
use crate::protocol::commands::Command;
use crate::render::{font::GameFonts, main_menu::GameRole, textures::GameTextures};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Headless,
    Local,
    Host,
}

impl Mode {
    fn driver(self) -> std::io::Result<UdpDriver> {
        match self {
            Self::Headless | Self::Local => Ok(UdpDriver::local()),
            Self::Host => UdpDriver::host("127.0.0.1:0"),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
enum Event {
    MoveEast,
    DashEast,
    Pause,
    Resume,
    Retreat,
    Rest,
}

const SCRIPT: [(u32, Event); 6] = [
    (0, Event::MoveEast),
    (4, Event::DashEast),
    (8, Event::Pause),
    (8, Event::Resume),
    (12, Event::Retreat),
    (64, Event::Rest),
];
const SCENARIO_SECONDS: f32 = 4.8;

impl Event {
    fn command(self) -> Command {
        let movement = match self {
            Self::MoveEast | Self::DashEast => Vec2::X,
            Self::Retreat => -Vec2::X,
            Self::Rest => Vec2::ZERO,
            Self::Pause | Self::Resume => {
                return Command::TogglePause {
                    player_id: 0,
                    paused: self == Self::Pause,
                };
            }
        };
        Command::BossInput {
            player_id: 1,
            move_dir: movement.into(),
            aim_dir: Vec2::X.into(),
            dash_pressed: self == Self::DashEast,
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
struct GameTick {
    tick: u32,
    digest: String,
    boss_health_bits: u32,
    boss_xp_bits: u32,
    knockback_velocity_bits: [u32; 2],
    dashes: usize,
    meditating_bosses: usize,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
struct VisualTick {
    tick: u32,
    particles: usize,
    texts: Vec<String>,
    lightning_arcs: usize,
    shake_bits: u32,
    audio: Vec<String>,
}

#[derive(Default, Serialize)]
struct Journal {
    commands: Vec<(u32, Event)>,
    gameplay: Vec<GameTick>,
    presentation: Vec<VisualTick>,
}

impl Journal {
    fn record(&mut self, world: &mut World, summary: TickSummary) {
        // The fixture stays below the replication limits. Include internal gameplay
        // state that the snapshot omits, and remove its visual-only arcs.
        let mut snapshot = WorldSnapshot::from_frame(&world.replication_frame(), 0);
        snapshot.lightning_arcs.clear();
        let mobs = world
            .mobs
            .iter()
            .map(|mob| (mob.id, mob.knockback_vel.to_array(), mob.attack_timer))
            .collect::<Vec<_>>();
        let projectiles = world
            .projectiles
            .iter()
            .map(|projectile| (projectile.id, projectile.pierce))
            .collect::<Vec<_>>();
        let inventories = world.bosses.iter().map(|boss| &boss.boss_inventory).collect::<Vec<_>>();
        let state = (
            snapshot,
            inventories,
            mobs,
            projectiles,
            world.next_entity_id,
            world.simulation_rng_preview(),
            world.bosses[0].input_move_dir.to_array(),
            world.bosses[0].input_aim_dir.to_array(),
            world.bosses[0].input_dash_pressed,
            world.bosses[0].boss_damage_taken_timer,
            world.pending_damage_count(),
        );
        let bytes = postcard::to_allocvec(&state).expect("serialize replay gameplay");
        let digest = crate::ai::content_hash_hex(&bytes);
        let tick = world.simulation_tick;
        self.gameplay.push(GameTick {
            tick,
            digest,
            boss_health_bits: world.bosses[0].boss_health.current.to_bits(),
            boss_xp_bits: world.bosses[0].boss_inventory.current_xp.to_bits(),
            knockback_velocity_bits: world
                .mobs
                .first()
                .map_or([0; 2], |mob| mob.knockback_vel.to_array().map(f32::to_bits)),
            dashes: summary.dashes,
            meditating_bosses: summary.meditating_bosses,
        });
        let effects = world.visual_effects();
        self.presentation.push(VisualTick {
            tick,
            particles: effects.particles.len(),
            texts: effects
                .floating_texts
                .iter()
                .map(|text| text.text.clone())
                .collect(),
            lightning_arcs: effects.lightning_arcs.len(),
            shake_bits: effects.screen_shake.to_bits(),
            audio: world
                .drain_audio_events()
                .map(|event| format!("{event:?}"))
                .collect(),
        });
    }

    fn write(&self, output: &Path) -> Result<(), Box<dyn std::error::Error>> {
        std::fs::write(output, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}

struct Replay {
    mode: Mode,
    world: World,
    driver: UdpDriver,
    director: DirectorModel,
    accumulator: FrameTickAccumulator,
    paused: bool,
    frame_commands: Vec<Command>,
    journal: Journal,
}

impl Replay {
    fn new(mode: Mode, show_vfx: bool) -> std::io::Result<Self> {
        let mut world = World::seeded(202, mode == Mode::Headless);
        crate::core::visual_rand::seed(202);
        world.match_rules = MatchRules::with_cap_seconds(SCENARIO_SECONDS);
        world.set_presentation_suppressed(!show_vfx);
        world.bosses[0].human_controlled = true;
        world.bosses[0].boss_pos = vec2(1000.0, 1000.0);
        world.bosses[0].boss_health.current *= 0.5;
        world.bosses[0].boss_inventory.weapons.clear();
        world.run_authoritative(|world| {
            crate::content::mobs::spawn_single_mob_at_pos(world, 1, vec2(1230.0, 1000.0));
            for index in 0..32 {
                crate::content::mobs::spawn_single_mob_at_pos(
                    world,
                    1,
                    vec2(5_000.0 + index as f32 * 180.0, 5_000.0),
                );
            }
        });
        for mob in &mut world.mobs {
            mob.speed = 0.0;
            mob.damage = 0.0;
            mob.health = crate::ecs::components::combat::Health::new(200.0);
        }
        world.rebuild_spatial_grid();
        Ok(Self {
            world,
            mode,
            driver: mode.driver()?,
            director: DirectorModel::default(),
            accumulator: FrameTickAccumulator::default(),
            paused: false,
            frame_commands: Vec::new(),
            journal: Journal::default(),
        })
    }

    fn frame(&mut self, elapsed_secs: f32) {
        let boundary = self.world.simulation_tick;
        let was_running = !self.paused;
        if let Some(&(at, event)) = SCRIPT.get(self.journal.commands.len()) {
            assert!(
                boundary <= at,
                "frame crossed command boundary {at} at tick {boundary}"
            );
            if boundary == at {
                self.driver.send_command(event.command());
                self.journal.commands.push((boundary, event));
            }
        }
        crate::apply_pending_frame_commands(
            &mut self.world, &mut self.driver, &mut self.paused, &mut self.frame_commands,
        );
        assert_eq!(
            self.world.simulation_tick, boundary,
            "command batch advanced physics"
        );
        if was_running && !self.paused {
            if self.mode == Mode::Headless {
                let summary = tick::step_match(&mut self.world, None, |_| {}).unwrap();
                self.journal.record(&mut self.world, summary);
            } else {
                crate::advance_runtime_frame(
                    &mut self.world,
                    &mut self.accumulator,
                    elapsed_secs,
                    GameRole::Director,
                    &self.director,
                    &mut BossInput {
                        movement: Vec2::ZERO,
                        aim: Vec2::X,
                        dash: false,
                    },
                    |_| {},
                    |world, summary| self.journal.record(world, summary),
                );
            }
        } else {
            self.accumulator.reset();
        }
        self.driver.publish_snapshot(&self.world.replication_frame());
    }
}

fn run(
    mode: Mode,
    vfx: bool,
    frame_pattern: &[f32],
) -> Result<Journal, Box<dyn std::error::Error>> {
    let mut replay = Replay::new(mode, vfx)?;
    for frame in 0..2_000 {
        replay.frame(frame_pattern[frame % frame_pattern.len()]);
        if tick::match_finished(&replay.world) {
            return Ok(replay.journal);
        }
    }
    Err("replay failed to reach the configured cap".into())
}

pub fn run_cli(args: &[String]) {
    let mode = match args.first().map(String::as_str) {
        Some("headless") => Mode::Headless,
        Some("local") => Mode::Local,
        Some("host") => Mode::Host,
        _ => {
            eprintln!("Usage: --audit-replay <headless|local|host> <journal.json> [--no-vfx]");
            std::process::exit(2);
        }
    };
    let Some(output) = args.get(1) else {
        eprintln!("--audit-replay requires an output path");
        std::process::exit(2);
    };
    let output = PathBuf::from(output);
    let vfx = !args.iter().any(|arg| arg == "--no-vfx");
    if mode == Mode::Headless {
        run(mode, vfx, &[0.05])
            .and_then(|journal| journal.write(&output))
            .expect("headless replay");
    } else {
        macroquad::Window::from_config(crate::window_conf(), run_window(mode, vfx, output));
    }
}

async fn run_window(mode: Mode, vfx: bool, output: PathBuf) {
    let fonts = GameFonts::load();
    let textures = GameTextures::load().await;
    let mut replay = Replay::new(mode, vfx).expect("create window replay driver");
    while !tick::match_finished(&replay.world) {
        // A repeatable 60 Hz budget drives the real window. The test matrix
        // separately exercises underruns, jitter and catch-up frames.
        replay.frame(1.0 / 60.0);
        let target = replay.world.bosses[0].boss_pos;
        set_camera(&Camera2D {
            target,
            zoom: vec2(2.0 / screen_width(), -2.0 / screen_height()),
            ..Default::default()
        });
        crate::render::renderer::render_world(&replay.world.render_frame(), &fonts, &textures, target, 1.0);
        next_frame().await;
    }
    replay
        .journal
        .write(&output)
        .expect("write window replay journal");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_same_gameplay(expected: &Journal, actual: &Journal, context: &str) {
        assert_eq!(expected.commands, actual.commands, "{context}");
        assert_eq!(expected.gameplay.len(), actual.gameplay.len(), "{context}");
        for (index, (a, b)) in expected.gameplay.iter().zip(&actual.gameplay).enumerate() {
            assert_eq!(
                a,
                b,
                "{context}, gameplay tick {}\nvisual baseline {:?}\nvisual actual {:?}",
                index + 1,
                expected.presentation[index],
                actual.presentation[index]
            );
        }
    }

    #[test]
    fn scripted_replay_matches_each_tick_across_modes_frame_budgets_and_rayon_pools() {
        let expected = run(Mode::Headless, false, &[0.05]).unwrap();
        assert_eq!(expected.commands, SCRIPT);
        assert_eq!(expected.gameplay.len(), 96);
        assert_eq!(expected.gameplay[4].dashes, 1);
        assert!(f32::from_bits(expected.gameplay[4].knockback_velocity_bits[0]) > 0.0);
        assert!(expected.gameplay.last().unwrap().meditating_bosses > 0);
        assert!(
            f32::from_bits(expected.gameplay.last().unwrap().boss_health_bits)
                > f32::from_bits(expected.gameplay[0].boss_health_bits)
        );
        assert!(f32::from_bits(expected.gameplay.last().unwrap().boss_xp_bits) > 0.0);

        for threads in [1, 4, 8] {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            pool.install(|| {
                for mode in [Mode::Local, Mode::Host] {
                    for pattern in [&[1.0 / 144.0][..], &[0.025, 0.025, 0.15], &[0.25]] {
                        for vfx in [false, true] {
                            let actual = run(mode, vfx, pattern).unwrap();
                            assert_same_gameplay(
                                &expected,
                                &actual,
                                &format!("{mode:?}, {threads} workers, {pattern:?}, vfx={vfx}"),
                            );
                            assert_eq!(
                                actual.presentation[4]
                                    .audio
                                    .iter()
                                    .any(|event| event == "BossDash"),
                                vfx
                            );
                            assert_eq!(actual.presentation[4].particles > 0, vfx);
                        }
                    }
                }
            });
        }
    }

    #[test]
    fn all_caps_finish_from_tick_zero_in_headless_local_and_host() {
        let director = DirectorModel::default();
        for (seconds, expected) in [(30.0, 600), (60.0, 1_200), (300.0, 6_000), (1020.0, 20_400)] {
            for mode in [Mode::Headless, Mode::Local, Mode::Host] {
                let mut world = World::seeded(202, mode == Mode::Headless);
                world.match_rules = MatchRules::with_cap_seconds(seconds);
                world.bosses[0].human_controlled = true;
                world.bosses[0].boss_inventory.weapons.clear();
                let mut driver = mode.driver().unwrap();
                driver.send_command(Event::MoveEast.command());
                let mut paused = false;
                crate::apply_pending_frame_commands(&mut world, &mut driver, &mut paused, &mut Vec::new());
                let mut accumulator = FrameTickAccumulator::default();
                let mut ticks = 0;
                while !tick::match_finished(&world) {
                    if mode == Mode::Headless {
                        tick::step_match(&mut world, None, |_| {}).unwrap();
                        ticks += 1;
                    } else {
                        crate::advance_runtime_frame(
                            &mut world,
                            &mut accumulator,
                            0.25,
                            GameRole::Director,
                            &director,
                            &mut BossInput {
                                movement: Vec2::ZERO,
                                aim: Vec2::X,
                                dash: false,
                            },
                            |_| {},
                            |_, _| ticks += 1,
                        );
                    }
                    assert!(ticks <= expected, "cap exceeded for {mode:?}");
                }
                assert_eq!(ticks, expected, "{mode:?}, cap {seconds}");
                assert_eq!(world.simulation_tick, expected);
                assert_eq!(world.game_time, seconds);
                assert!(tick::step_match(&mut world, None, |_| panic!("past cap")).is_none());
            }
        }
    }
}
