use macroquad::prelude::{Camera2D, Color, Vec2};

use crate::ai::models::BossModel;
use crate::core::time::{GameClock, MatchRules};
use crate::ecs::world::{MatchView, World};
use crate::window_presentation::{PresentationState, RenderFrame};
use crate::network::client_projection::ClientProjection;
use crate::render::main_menu::{GameRole, PlayerSettings};
use crate::{
    MAP_HEIGHT, MAP_WIDTH, apply_player_profile, spawn_blood_altar_with_presentation, spawn_corner_obelisks,
};

/// Only the host and local game own simulation state.
pub(crate) enum PlayScene {
    Authority(World, PresentationState),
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
        let (world, presentation) = Self::new_world(settings, role, rules, model);
        Self::Authority(world, presentation)
    }

    fn new_world(
        settings: &PlayerSettings,
        role: GameRole,
        rules: MatchRules,
        model: Option<&BossModel>,
    ) -> (World, PresentationState) {
        let mut world = World::interactive();
        world.boss_model = model.cloned();
        apply_player_profile(&mut world, settings, role);
        world.match_rules = rules;
        let mut presentation = PresentationState::interactive();
        spawn_blood_altar_with_presentation(
            &mut presentation,
            &mut world,
            Vec2::new(MAP_WIDTH * 0.5 - 280.0, MAP_HEIGHT * 0.5),
        );
        spawn_corner_obelisks(&mut world);
        (world, presentation)
    }

    pub fn restart(
        &mut self,
        driver: &mut impl crate::network::driver::NetworkDriver,
        settings: &PlayerSettings,
        role: GameRole,
        model: Option<&BossModel>,
    ) {
        if let Self::Authority(world, presentation) = self {
            driver.begin_match();
            (*world, *presentation) = Self::new_world(settings, role, world.match_rules, model);
            for command in driver.rejoin_commands() {
                anti_vs_sim::authority::execute_command_with_presentation(presentation, world, command);
            }
        }
    }

    pub fn view(&self) -> MatchView<'_> {
        match self {
            Self::Authority(world, _) => world.match_view(),
            Self::Guest(view) => view.match_view(),
        }
    }

    pub fn render_frame(&self) -> RenderFrame<'_> {
        match self {
            Self::Authority(world, presentation) => presentation.authority_frame(world),
            Self::Guest(view) => view.render_frame(),
        }
    }

    /// Input unprojection, arena drawing, culling and HUD all use this frame's target.
    pub fn camera(&self, free_pos: Vec2, zoom: f32, viewport: Vec2, follow: bool) -> Camera2D {
        let target = match self {
            Self::Guest(view) if follow => view.bosses.boss_pos[0],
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
            Self::Authority(world, _) => GameClock::from_world(world),
            Self::Guest(view) => GameClock::from_ticks(view.simulation_tick, view.match_rules),
        }
    }

    pub fn paused(&self) -> bool {
        match self {
            Self::Authority(world, _) => world.is_network_paused,
            Self::Guest(view) => view.is_network_paused,
        }
    }

    pub fn pause_initiator(&self) -> Option<&str> {
        match self {
            Self::Authority(world, _) => world.pause_initiator.as_deref(),
            Self::Guest(view) => view.pause_initiator.as_deref(),
        }
    }

    pub fn focus(&self) -> crate::ecs::bosses::BossRef<'_> {
        match self {
            Self::Authority(world, _) => world.bosses.row(0),
            Self::Guest(view) => view.bosses.row(0),
        }
    }

    pub fn focus_mut(&mut self) -> crate::ecs::bosses::BossMut<'_> {
        match self {
            Self::Authority(world, _) => world.bosses.row_mut(0),
            Self::Guest(view) => view.bosses.row_mut(0),
        }
    }

    pub fn queue_boss_waypoint(&mut self, pos: Vec2, append: bool) {
        match self {
            Self::Authority(world, presentation) => {
                if let Some(effect) = world.queue_boss_waypoint(pos, append) {
                    presentation.move_click_effects.push(effect);
                }
            }
            Self::Guest(view) => {
                if let Some(effect) = view.bosses.row_mut(0).queue_waypoint(pos, append) {
                    view.effects.move_click_effects.push(effect);
                }
            }
        }
    }

    pub fn add_floating_text(&mut self, pos: Vec2, text: String, color: Color, scale: f32) {
        match self {
            Self::Authority(_, presentation) => presentation.add_floating_text(pos, text, color, scale),
            Self::Guest(view) => view.effects.add_floating_text(pos, text, color, scale),
        }
    }
}
