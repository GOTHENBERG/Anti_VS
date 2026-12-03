use macroquad::prelude::{Camera2D, Color, Vec2};

use crate::ai::models::BossModel;
use crate::core::time::{GameClock, MatchRules};
use crate::ecs::world::{BossPlayerState, MatchView, RenderFrame, World};
use crate::network::client_projection::ClientProjection;
use crate::render::main_menu::{GameRole, PlayerSettings};
use crate::{
    MAP_HEIGHT, MAP_WIDTH, apply_player_profile, spawn_blood_altar, spawn_corner_obelisks,
};

/// Only the host and local game own simulation state.
pub(crate) enum PlayScene {
    Authority(World),
    Guest(ClientProjection),
}

impl PlayScene {
    pub fn new(
        guest: bool,
        settings: &PlayerSettings,
        role: GameRole,
        rules: MatchRules,
        model: Option<&BossModel>,
    ) -> Self {
        if guest {
            return Self::Guest(ClientProjection::default());
        }
        Self::Authority(Self::new_world(settings, role, rules, model))
    }

    fn new_world(
        settings: &PlayerSettings,
        role: GameRole,
        rules: MatchRules,
        model: Option<&BossModel>,
    ) -> World {
        let mut world = World::interactive();
        world.boss_model = model.cloned();
        apply_player_profile(&mut world, settings, role);
        world.match_rules = rules;
        spawn_blood_altar(
            &mut world,
            Vec2::new(MAP_WIDTH * 0.5 - 280.0, MAP_HEIGHT * 0.5),
        );
        spawn_corner_obelisks(&mut world);
        world
    }

    pub fn restart(
        &mut self,
        driver: &mut impl crate::network::driver::NetworkDriver,
        settings: &PlayerSettings,
        role: GameRole,
        model: Option<&BossModel>,
    ) {
        if let Self::Authority(world) = self {
            driver.begin_match();
            *world = Self::new_world(settings, role, world.match_rules, model);
            for command in driver.rejoin_commands() {
                crate::execute_command(world, command);
            }
        }
    }

    pub fn view(&self) -> MatchView<'_> {
        match self {
            Self::Authority(world) => world.match_view(),
            Self::Guest(view) => view.match_view(),
        }
    }

    pub fn render_frame(&self) -> RenderFrame<'_> {
        match self {
            Self::Authority(world) => world.render_frame(),
            Self::Guest(view) => view.render_frame(),
        }
    }

    /// Input unprojection, arena drawing, culling and HUD all use this frame's target.
    pub fn camera(&self, free_pos: Vec2, zoom: f32, viewport: Vec2, follow: bool) -> Camera2D {
        let target = match self {
            Self::Guest(view) if follow => view.bosses[0].boss_pos,
            _ => free_pos,
        };
        Camera2D {
            target,
            zoom: Vec2::splat(2.0 * zoom) / viewport,
            ..Default::default()
        }
    }

    pub fn clock(&self) -> GameClock {
        match self {
            Self::Authority(world) => GameClock::from_world(world),
            Self::Guest(view) => GameClock::from_ticks(view.simulation_tick, view.match_rules),
        }
    }

    pub fn paused(&self) -> bool {
        match self {
            Self::Authority(world) => world.is_network_paused,
            Self::Guest(view) => view.is_network_paused,
        }
    }

    pub fn pause_initiator(&self) -> Option<&str> {
        match self {
            Self::Authority(world) => world.pause_initiator.as_deref(),
            Self::Guest(view) => view.pause_initiator.as_deref(),
        }
    }

    pub fn focus(&self) -> &BossPlayerState {
        match self {
            Self::Authority(world) => &world.bosses[0],
            Self::Guest(view) => &view.bosses[0],
        }
    }

    pub fn focus_mut(&mut self) -> &mut BossPlayerState {
        match self {
            Self::Authority(world) => &mut world.bosses[0],
            Self::Guest(view) => &mut view.bosses[0],
        }
    }

    pub fn queue_boss_waypoint(&mut self, pos: Vec2, append: bool) {
        match self {
            Self::Authority(world) => world.queue_boss_waypoint(pos, append),
            Self::Guest(view) => {
                if let Some(effect) = view.bosses[0].queue_waypoint(pos, append) {
                    view.effects.move_click_effects.push(effect);
                }
            }
        }
    }

    pub fn add_floating_text(&mut self, pos: Vec2, text: String, color: Color, scale: f32) {
        match self {
            Self::Authority(world) => world.add_floating_text(pos, text, color, scale),
            Self::Guest(view) => view.effects.add_floating_text(pos, text, color, scale),
        }
    }
}
