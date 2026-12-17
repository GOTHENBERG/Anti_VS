use crate::presentation::*;
use glam::Vec2;

use crate::core::time::{FIXED_SIM_DT, MatchRules, ticks_to_seconds};
use crate::ecs::world::{PlayerId, World};
#[cfg(feature = "state-observer")]
use crate::ecs::observer::{Barrier, FileObserver};

use super::{boss_ai, coop, director};

#[derive(Clone, Copy, Debug)]
pub struct BossInput {
    pub movement: Vec2,
    pub aim: Vec2,
    pub dash: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct AcceptedRemoteDash {
    pub action_id: u64,
    pub input: BossInput,
}

pub(crate) fn log_remote_dash(event: &str, player_id: PlayerId, action_id: u64, tick: u32) {
    eprintln!("[net] action=dash event={event} slot={player_id} action_id={action_id} tick={tick}");
}

impl BossInput {
    pub fn sanitized(self, facing: Vec2) -> Self {
        fn finite_direction(value: Vec2) -> Vec2 {
            if !value.is_finite() {
                Vec2::ZERO
            } else if !value.length_squared().is_finite() {
                value / value.abs().max_element()
            } else {
                value
            }
        }

        let movement = finite_direction(self.movement).clamp_length_max(1.0);
        let aim = finite_direction(self.aim);
        let aim = if aim.length_squared() > 0.01 {
            aim.normalize()
        } else if facing.is_finite() && facing.length_squared().is_finite() && facing.length_squared() > 0.01 {
            facing
        } else {
            Vec2::X
        };
        Self { movement, aim, dash: self.dash && self.movement.is_finite() && self.aim.is_finite() }
    }
}

#[derive(Default)]
pub struct TickSummary {
    pub distance_walked: f32,
    pub dashes: usize,
    pub meditating_bosses: usize,
}

impl TickSummary {
    fn record_motion(&mut self, motion: boss_ai::BossMotion) {
        self.distance_walked += motion.distance_walked;
        self.dashes += usize::from(motion.dashed);
    }
}

pub fn match_finished(world: &World) -> bool {
    world.simulation_tick >= world.match_rules.cap_ticks() || !world.any_boss_alive()
}

/// The caller services pending commands before stepping. A paused or finished
/// match neither advances time nor invokes the Director decision callback.
pub fn step_match(
    world: &mut World,
    boss_input: Option<BossInput>,
    director_decision: impl FnOnce(&mut World),
) -> Option<TickSummary> {
    step_match_with_presentation(&mut NoPresentation, world, boss_input, |world, _| director_decision(world))
}

pub fn step_match_with_presentation(
    presentation: &mut dyn PresentationSink,
    world: &mut World,
    boss_input: Option<BossInput>,
    director_decision: impl FnOnce(&mut World, &mut dyn PresentationSink),
) -> Option<TickSummary> {
    if world.is_network_paused || match_finished(world) {
        return None;
    }
    Some(world.run_authoritative(|world| advance_tick(presentation, world, boss_input, director_decision,
        #[cfg(feature = "state-observer")]
        None,
    )))
}

#[cfg(feature = "state-observer")]
pub(crate) fn step_match_observed(world: &mut World, observer: &mut FileObserver) -> Option<TickSummary> {
    if world.is_network_paused || match_finished(world) { return None; }
    observer.stored(world, Barrier::BeforeTick);
    let result = world.run_authoritative(|world| {
        advance_tick(&mut NoPresentation, world, None, |_, _| {}, Some(observer))
    });
    observer.stored(world, Barrier::TickCommitted);
    Some(result)
}

fn advance_tick(
    presentation: &mut dyn PresentationSink,
    world: &mut World,
    boss_input: Option<BossInput>,
    director_decision: impl FnOnce(&mut World, &mut dyn PresentationSink),
    #[cfg(feature = "state-observer")]
    mut observer: Option<&mut FileObserver>,
) -> TickSummary {
    world.simulation_tick += 1;
    world.game_time = ticks_to_seconds(world.simulation_tick);
    let dt = FIXED_SIM_DT;
    #[cfg(feature = "allocation-profile")]
    crate::allocation_profile::begin_phase(crate::allocation_profile::Phase::Decisions);
    director::update_director(world, dt);
    if MatchRules::director_decision_due(world.simulation_tick) {
        director_decision(world, presentation);
    }

    let mut summary = TickSummary::default();
    for actor in 0..world.bosses.len() {
        let player = world.bosses.row_mut(actor);
        let input = if actor == 0 { boss_input } else { None }
            .map(|input| input.sanitized(*player.boss_facing))
            .or_else(|| player.human_controlled.then(|| BossInput {
                movement: *player.input_move_dir,
                aim: *player.input_aim_dir,
                dash: std::mem::take(&mut *player.input_dash_pressed),
            }));
        let pending_dash = player.accepted_remote_dash.take();
        let player_id = *player.id;
        let input = pending_dash.map(|dash| dash.input).or(input);
        let motion = update_boss(presentation, world, actor, input);
        if let Some(dash) = pending_dash {
            let event = if motion.dashed { "applied" } else { "skipped" };
            log_remote_dash(event, player_id, dash.action_id, world.simulation_tick);
        }
        summary.record_motion(motion);
    }

    #[cfg(feature = "state-observer")]
    if let Some(obs) = observer.as_deref_mut() { obs.active(world, Barrier::DecisionsDone); }
    #[cfg(feature = "allocation-profile")]
    crate::allocation_profile::begin_phase(crate::allocation_profile::Phase::Skills);
    coop::update_all_boss_effects_with_presentation(presentation, world, dt);
    summary.meditating_bosses = world.bosses.iter().filter(|player| player.boss_still_time >= 1.2).count();
    #[cfg(feature = "state-observer")]
    if let Some(obs) = observer.as_deref_mut() { obs.active(world, Barrier::SkillsDone); }
    coop::update_post_effects_tick_inner(presentation, world, dt,
        #[cfg(feature = "state-observer")]
        observer,
    );
    summary
}

fn update_boss(presentation: &mut dyn PresentationSink, world: &mut World, actor: usize, input: Option<BossInput>) -> boss_ai::BossMotion {
    if let Some(input) = input {
        boss_ai::update_player_boss_with_presentation(presentation, world, actor, FIXED_SIM_DT, input.movement, input.aim, input.dash)
    } else {
        boss_ai::update_boss_ai_with_presentation(presentation, world, actor, FIXED_SIM_DT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::time::BossDecisionInterval;

    #[test]
    fn tick_uses_match_rules_for_both_ai_schedules() {
        for ms in [50.0, 100.0, 150.0, 200.0] {
            let interval = BossDecisionInterval::from_millis(ms);
            let mut world = World::seeded(93, true);
            world.match_rules = MatchRules::training(30.0, interval);
            world.boss_model = Some(crate::ai::models::BossModel::default());
            let mut director_ticks = Vec::new();

            for tick in 1..=17 {
                step_match(&mut world, None, |world| director_ticks.push(world.simulation_tick)).unwrap();
                assert!(world.bosses.boss_policy_has_cached_action[0]);
                assert_eq!(world.bosses.boss_policy_think_ticks[0], (tick - 1) % interval.ticks());
            }
            assert_eq!(director_ticks, [1, 9, 17]);
        }
    }

    #[test]
    fn paused_tick_runs_no_decisions_and_match_ends_on_exact_tick() {
        let mut world = World::new();
        world.is_headless = true;
        world.bosses.human_controlled[0] = true;
        for duration in [30.0, 60.0, 300.0, 1020.0] {
            world.match_rules = MatchRules::with_cap_seconds(duration);
            let last_tick = world.match_rules.cap_ticks();
            world.simulation_tick = last_tick - 1;
            world.game_time = ticks_to_seconds(world.simulation_tick);
            world.is_network_paused = true;
            assert!(step_match(&mut world, None, |_| panic!("paused")).is_none());
            assert_eq!(world.simulation_tick, last_tick - 1);
            world.is_network_paused = false;
            assert!(step_match(&mut world, None, |_| {}).is_some());
            assert_eq!(world.game_time, duration);
            assert!(match_finished(&world));
            assert!(step_match(&mut world, None, |_| panic!("finished")).is_none());
        }
    }

    #[test]
    fn interleaved_worlds_keep_independent_random_streams() {
        use crate::core::rand;
        fn next_draw(world: &mut World) -> u32 {
            let mut draw = None;
            while draw.is_none() {
                step_match(world, None, |_| draw = Some(rand::u32(0..u32::MAX))).unwrap();
            }
            draw.unwrap()
        }

        let (mut a, mut b) = (World::seeded(19, true), World::seeded(61, true));
        let (mut only_a, mut only_b) = (World::seeded(19, true), World::seeded(61, true));
        rand::seed(77);
        let unrelated = rand::u32(0..u32::MAX);
        rand::seed(77);
        let expected_a: Vec<_> = (0..16).map(|_| next_draw(&mut only_a)).collect();
        let expected_b: Vec<_> = (0..16).map(|_| next_draw(&mut only_b)).collect();
        assert_ne!(expected_a, expected_b);
        assert_eq!(rand::u32(0..u32::MAX), unrelated);
        for (a_draw, b_draw) in expected_a.into_iter().zip(expected_b) {
            assert_eq!(next_draw(&mut a), a_draw);
            let _ = rand::u32(0..u32::MAX);
            assert_eq!(next_draw(&mut b), b_draw);
        }
    }
}
