//! Application of commands at the authoritative tick boundary.
use glam::Vec2;

use crate::content::mobs::{get_squad_config, spawn_squad_perimeter};
use crate::content::structures::{
    STRUCTURE_WALL, WALL_COST, altar_cooldown, altar_cost, altar_tier_from_structure_type,
    can_place_blood_altar, can_place_wall, snap_altar_to_grid, snap_to_build_grid,
    try_spawn_tier_altar_with_presentation, try_spawn_wall_with_presentation,
};
use crate::core::{MAP_HEIGHT, MAP_WIDTH, time::FIXED_SIM_DT};
use crate::ecs::systems::tick::{self, BossInput};
use crate::ecs::world::{MAX_BOSSES, PRIMARY_BOSS_ID, PlayerId, World, valid_boss_id};
use crate::presentation::*;
use crate::protocol::{
    commands::{Command, PlayerAction},
    snapshot::perk_offer_stamp,
};

pub fn apply_match_pause(world: &mut World, player_id: u8, paused: bool) {
    world.is_network_paused = paused;
    world.pause_initiator = paused.then(|| {
        if player_id == 0 {
            "Директор (Хост)".to_string()
        } else if player_id == world.bosses[0].id {
            format!("Босс ({})", world.bosses[0].boss_name)
        } else {
            format!("Босс #{}", player_id)
        }
    });
}

pub fn apply_remote_action(
    world: &mut World,
    player_id: PlayerId,
    action_id: u64,
    action: PlayerAction,
) -> bool {
    apply_remote_action_with_presentation(&mut NoPresentation, world, player_id, action_id, action)
}

pub fn apply_remote_action_with_presentation(
    presentation: &mut dyn PresentationSink,
    world: &mut World,
    player_id: PlayerId,
    action_id: u64,
    action: PlayerAction,
) -> bool {
    let accepted = !tick::match_finished(world)
        && world.run_authoritative(|world| match action {
            PlayerAction::Pause { paused } => {
                apply_match_pause(world, player_id, paused);
                true
            }
            PlayerAction::SelectPerk {
                choice_index,
                offer,
            } => perk_offer_stamp(world, player_id) == Some(offer)
                && crate::ecs::systems::coop::apply_player_perk_choice_by_index_with_presentation(
                    presentation,
                    world,
                    player_id,
                    choice_index,
                ),
            PlayerAction::Dash { move_dir, aim_dir } => {
                if world.is_network_paused || !move_dir.is_finite() || !aim_dir.is_finite() {
                    return false;
                }
                if let Some(player) = world.boss_by_id_mut(player_id).filter(|boss| {
                    boss.human_controlled
                        && boss.boss_health.is_alive()
                        && boss.boss_dash_cooldown <= FIXED_SIM_DT
                        && !boss.input_dash_pressed
                        && boss.accepted_remote_dash.is_none()
                }) {
                    player.accepted_remote_dash = Some(tick::AcceptedRemoteDash {
                        action_id,
                        input: BossInput {
                            movement: move_dir.into(),
                            aim: aim_dir.into(),
                            dash: true,
                        }
                        .sanitized(player.boss_facing),
                    });
                    true
                } else {
                    false
                }
            }
        });
    if matches!(action, PlayerAction::Dash { .. }) {
        let event = if accepted { "accepted" } else { "rejected" };
        tick::log_remote_dash(event, player_id, action_id, world.simulation_tick);
    }
    accepted
}

pub fn execute_command(world: &mut World, cmd: Command) {
    execute_command_with_presentation(&mut NoPresentation, world, cmd)
}

pub fn execute_command_with_presentation(
    presentation: &mut dyn PresentationSink,
    world: &mut World,
    cmd: Command,
) {
    world.run_authoritative(|world| execute_command_inner(presentation, world, cmd));
}

fn execute_command_inner(presentation: &mut dyn PresentationSink, world: &mut World, cmd: Command) {
    match cmd {
        Command::SelectPerk {
            player_id,
            choice_index,
        } => {
            crate::ecs::systems::coop::apply_player_perk_choice_by_index_with_presentation(
                presentation,
                world,
                player_id,
                choice_index,
            );
        }
        Command::SpawnSquad { director_id, tier } => {
            if !(1..=18).contains(&tier) {
                return;
            }
            let config = get_squad_config(tier);
            let is_hero = tier >= 17;
            let can_hero_spawn = if is_hero {
                let any_obelisk_active = world.structures.iter().any(|s| {
                    s.structure_type == crate::content::structures::STRUCTURE_OBELISK && s.is_active
                });
                let hero_alive = world.mobs.visible().any_live_hero();
                let cooldown_ready = world
                    .directors
                    .iter()
                    .find(|d| d.id == director_id)
                    .map_or(false, |d| d.hero_cooldown <= 0.0);
                !any_obelisk_active && !hero_alive && cooldown_ready
            } else {
                true
            };
            let can_spawn = can_hero_spawn
                && if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id)
                {
                    director.spend_points(config.cost)
                } else {
                    false
                };
            if can_spawn {
                spawn_squad_perimeter(world, tier);
                if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                    director.time_since_last_spawn = 0.0;
                    if is_hero {
                        director.hero_cooldown = director.hero_max_cooldown;
                    }
                }
                presentation.push_audio(AudioEvent::SummonMob);
            }
        }
        Command::SpawnSquadMax { director_id, tier } => {
            if !(1..=18).contains(&tier) {
                return;
            }
            if tier >= 17 {
                execute_command_inner(
                    presentation,
                    world,
                    Command::SpawnSquad { director_id, tier },
                );
                return;
            }
            let config = get_squad_config(tier);
            let mut count = 0;
            if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                let is_unlocked = director.total_points_spent >= config.unlock_spent_threshold;
                if is_unlocked {
                    while director.spend_points(config.cost) && count < 50 {
                        count += 1;
                    }
                }
            }
            for _ in 0..count {
                spawn_squad_perimeter(world, tier);
            }
            if count > 0 {
                if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                    director.time_since_last_spawn = 0.0;
                }
                presentation.push_audio(AudioEvent::SummonMob);
                presentation.add_floating_text(
                    world.bosses[0].boss_pos,
                    format_args!("ПРИЗЫВ НА ВСЕ: +{} отрядов {}!", count, config.name),
                    Tint::Gold,
                    1.5,
                );
            }
        }
        Command::UpgradeDirectorGrade {
            director_id,
            grade_type,
        } => {
            let mut notification = None;
            let mut carapace_upgraded = false;
            if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                match grade_type {
                    0 => {
                        if director.grade_fury < crate::ecs::world::MAX_DIRECTOR_GRADE {
                            let cost = 100.0 * (director.grade_fury as f32 + 1.0);
                            if director.spend_points(cost) {
                                director.grade_fury += 1;
                                notification =
                                    Some(("ЯРОСТЬ КРОВИ", director.grade_fury, Tint::Red));
                            }
                        }
                    }
                    1 => {
                        if director.grade_carapace < crate::ecs::world::MAX_DIRECTOR_GRADE {
                            let cost = 120.0 * (director.grade_carapace as f32 + 1.0);
                            if director.spend_points(cost) {
                                director.grade_carapace += 1;
                                carapace_upgraded = true;
                                notification =
                                    Some(("ПАНЦИРЬ", director.grade_carapace, Tint::SkyBlue));
                            }
                        }
                    }
                    2 => {
                        if director.grade_pestilence < crate::ecs::world::MAX_DIRECTOR_GRADE {
                            let cost = 150.0 * (director.grade_pestilence as f32 + 1.0);
                            if director.spend_points(cost) {
                                director.grade_pestilence += 1;
                                notification =
                                    Some(("ЧУМНЫЕ СПОРЫ", director.grade_pestilence, Tint::Lime));
                            }
                        }
                    }
                    _ => {}
                }
            }
            if carapace_upgraded {
                crate::content::structures::upgrade_structure_carapace(world, 1);
            }
            if let Some((name, level, tint)) = notification {
                presentation.add_floating_text(
                    world.bosses[0].boss_pos,
                    format_args!("{name} (Ур. {level})"),
                    tint,
                    1.4,
                );
                presentation.push_audio(AudioEvent::UpgradeGrade);
            }
        }
        Command::UpgradeDirectorGradeMax {
            director_id,
            grade_type,
        } => {
            let mut notification = None;
            let mut carapace_upgrades = 0u32;
            if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                let mut upgraded = 0;
                match grade_type {
                    0 => {
                        while upgraded < 1000
                            && director.grade_fury < crate::ecs::world::MAX_DIRECTOR_GRADE
                        {
                            let cost = 100.0 * (director.grade_fury as f32 + 1.0);
                            if director.spend_points(cost) {
                                director.grade_fury += 1;
                                upgraded += 1;
                            } else {
                                break;
                            }
                        }
                        if upgraded > 0 {
                            notification =
                                Some(("ЯРОСТЬ КРОВИ", upgraded, director.grade_fury, Tint::Red));
                        }
                    }
                    1 => {
                        while upgraded < 1000
                            && director.grade_carapace < crate::ecs::world::MAX_DIRECTOR_GRADE
                        {
                            let cost = 120.0 * (director.grade_carapace as f32 + 1.0);
                            if director.spend_points(cost) {
                                director.grade_carapace += 1;
                                upgraded += 1;
                            } else {
                                break;
                            }
                        }
                        carapace_upgrades = upgraded;
                        if upgraded > 0 {
                            notification =
                                Some(("ПАНЦИРЬ", upgraded, director.grade_carapace, Tint::SkyBlue));
                        }
                    }
                    2 => {
                        while upgraded < 1000
                            && director.grade_pestilence < crate::ecs::world::MAX_DIRECTOR_GRADE
                        {
                            let cost = 150.0 * (director.grade_pestilence as f32 + 1.0);
                            if director.spend_points(cost) {
                                director.grade_pestilence += 1;
                                upgraded += 1;
                            } else {
                                break;
                            }
                        }
                        if upgraded > 0 {
                            notification = Some((
                                "ЧУМНЫЕ СПОРЫ",
                                upgraded,
                                director.grade_pestilence,
                                Tint::Lime,
                            ));
                        }
                    }
                    _ => {}
                }
            }
            crate::content::structures::upgrade_structure_carapace(world, carapace_upgrades);
            if let Some((name, upgraded, level, tint)) = notification {
                presentation.add_floating_text(
                    world.bosses[0].boss_pos,
                    format_args!("{name} (+{upgraded} ур. -> Ур. {level})"),
                    tint,
                    1.5,
                );
                presentation.push_audio(AudioEvent::UpgradeGrade);
            }
        }
        Command::PlaceStructure {
            director_id,
            structure_type,
            pos,
        } => {
            let pos = Vec2::from(pos);
            if !crate::core::is_map_position(pos) {
                return;
            }
            match structure_type {
                STRUCTURE_WALL => {
                    let clamped_pos = snap_to_build_grid(pos);
                    let mut can_build = false;
                    if can_place_wall(world, clamped_pos) {
                        if let Some(director) =
                            world.directors.iter_mut().find(|d| d.id == director_id)
                        {
                            if director.wall_cooldown <= 0.0 && director.spend_points(WALL_COST) {
                                director.wall_cooldown = director.wall_max_cooldown;
                                can_build = true;
                            }
                        }
                    }
                    if can_build {
                        try_spawn_wall_with_presentation(presentation, world, clamped_pos);
                        presentation.push_audio(AudioEvent::AltarBuild);
                    }
                }
                altar_type if altar_tier_from_structure_type(altar_type).is_some() => {
                    let tier = altar_tier_from_structure_type(altar_type).unwrap_or(1);
                    let cost = altar_cost(tier);
                    let cooldown = altar_cooldown(tier);
                    let clamped_pos = snap_altar_to_grid(pos);
                    let mut can_build = false;
                    if can_place_blood_altar(world, clamped_pos) {
                        if let Some(director) =
                            world.directors.iter_mut().find(|d| d.id == director_id)
                        {
                            if director.altar_cooldown_for_tier(tier) <= 0.0
                                && director.spend_points(cost)
                            {
                                director.set_altar_cooldown_for_tier(tier, cooldown);
                                can_build = true;
                            }
                        }
                    }
                    if can_build {
                        try_spawn_tier_altar_with_presentation(
                            presentation,
                            world,
                            clamped_pos,
                            tier,
                        );
                        presentation.push_audio(AudioEvent::AltarBuild);
                    }
                }
                _ => {}
            }
        }
        Command::JoinBoss {
            player_id,
            name,
            skin,
            ready,
        } => {
            if !valid_boss_id(player_id) {
                return;
            }
            if player_id != PRIMARY_BOSS_ID && world.boss_by_id(player_id).is_none() {
                let angle =
                    (player_id - 2) as f32 * std::f32::consts::TAU / (MAX_BOSSES - 1) as f32;
                let spawn_pos = Vec2::new(MAP_WIDTH * 0.5, MAP_HEIGHT * 0.5)
                    + Vec2::new(angle.cos(), angle.sin()) * 150.0;
                world.add_coop_boss(player_id, spawn_pos, &name, skin);
            }
            if let Some(player) = world.boss_by_id_mut(player_id) {
                player.human_controlled = ready;
                player.boss_name = name.chars().take(32).collect();
                player.boss_skin = skin % 5;
                player.input_move_dir = Vec2::ZERO;
                player.input_dash_pressed = false;
            }
        }
        Command::BossInput {
            player_id,
            move_dir,
            aim_dir,
            dash_pressed,
        } => {
            if !move_dir.is_finite() || !aim_dir.is_finite() {
                return;
            }
            let input = BossInput {
                movement: move_dir.into(),
                aim: aim_dir.into(),
                dash: dash_pressed,
            };
            if let Some(player) = world.boss_by_id_mut(player_id) {
                let input = input.sanitized(player.boss_facing);
                player.input_move_dir = input.movement;
                player.input_aim_dir = input.aim;
                player.input_dash_pressed |= input.dash;
            }
        }
        Command::DisconnectBoss { player_id } => {
            if let Some(player) = world.boss_by_id_mut(player_id) {
                player.human_controlled = false;
                player.input_move_dir = Vec2::ZERO;
                player.input_dash_pressed = false;
            }
        }
        Command::SetMobPage { director_id, page } if page <= 2 => {
            if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                director.mob_page = page;
            }
        }
        _ => {}
    }
}
