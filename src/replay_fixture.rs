//! Shared replay scenario and journal serialization.
use glam::{Vec2, vec2};
use serde::Serialize;
use std::path::Path;

use crate::authority::{apply_match_pause, execute_command};
use crate::core::time::MatchRules;
use crate::ecs::systems::tick::{self, TickSummary};
use crate::ecs::world::World;
use crate::protocol::{commands::Command, snapshot::WorldSnapshot};

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub enum Event {
    MoveEast,
    DashEast,
    Pause,
    Resume,
    Retreat,
    Rest,
}

pub const SCRIPT: [(u32, Event); 6] = [
    (0, Event::MoveEast),
    (4, Event::DashEast),
    (8, Event::Pause),
    (8, Event::Resume),
    (12, Event::Retreat),
    (64, Event::Rest),
];
const SCENARIO_SECONDS: f32 = 4.8;

impl Event {
    pub fn command(self) -> Command {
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
pub struct GameTick {
    pub tick: u32,
    pub digest: String,
    pub boss_health_bits: u32,
    pub boss_xp_bits: u32,
    pub knockback_velocity_bits: [u32; 2],
    pub dashes: usize,
    pub meditating_bosses: usize,
}

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct VisualTick {
    pub tick: u32,
    pub particles: usize,
    pub texts: Vec<String>,
    pub lightning_arcs: usize,
    pub shake_bits: u32,
    pub audio: Vec<String>,
}

#[derive(Default, Serialize)]
pub struct Journal {
    pub commands: Vec<(u32, Event)>,
    pub gameplay: Vec<GameTick>,
    pub presentation: Vec<VisualTick>,
}

impl Journal {
    pub fn record(&mut self, world: &World, summary: TickSummary, presentation: VisualTick) {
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
        let inventories = world
            .bosses
            .iter()
            .map(|boss| &boss.boss_inventory)
            .collect::<Vec<_>>();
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
        self.presentation.push(presentation);
    }

    pub fn write(&self, output: &Path) -> Result<(), Box<dyn std::error::Error>> {
        std::fs::write(output, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}

pub fn scenario_world(headless: bool) -> World {
    let mut world = World::seeded(202, headless);
    world.match_rules = MatchRules::with_cap_seconds(SCENARIO_SECONDS);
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
    for slot in 0..world.mobs.len() {
        let mob = world.mobs.row_mut(slot);
        *mob.speed = 0.0;
        *mob.health = crate::ecs::components::combat::Health::new(200.0);
        world.mobs.damage_mut()[slot] = 0.0;
    }
    world.rebuild_spatial_grid();
    world
}

pub fn headless_journal() -> Journal {
    let mut world = scenario_world(true);
    let mut journal = Journal::default();
    while !tick::match_finished(&world) {
        let boundary = world.simulation_tick;
        let was_paused = world.is_network_paused;
        if let Some(&(at, event)) = SCRIPT.get(journal.commands.len()) {
            assert!(boundary <= at, "missed replay command at tick {at}");
            if boundary == at {
                match event.command() {
                    Command::TogglePause { player_id, paused } => {
                        apply_match_pause(&mut world, player_id, paused)
                    }
                    command => execute_command(&mut world, command),
                }
                journal.commands.push((boundary, event));
            }
        }
        if !was_paused && let Some(summary) = tick::step_match(&mut world, None, |_| {}) {
            let presentation = VisualTick {
                tick: world.simulation_tick,
                ..VisualTick::default()
            };
            journal.record(&world, summary, presentation);
        }
    }
    journal
}

pub fn run_headless(output: &Path) -> Result<(), Box<dyn std::error::Error>> {
    headless_journal().write(output)
}
