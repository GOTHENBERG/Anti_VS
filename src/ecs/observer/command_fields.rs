//! Canonical command evidence at the authority boundary (no wire DTO hashing).
use super::Fields;
use crate::protocol::commands::{Command, NetVec2, PlayerAction};

fn net(out: &mut Fields, p: &str, value: NetVec2) {
    let NetVec2 { x, y } = value;
    out.bits(format!("{p}.x"), x);
    out.bits(format!("{p}.y"), y);
}

pub(super) fn capture(out: &mut Fields, ordinal: u64, command: &Command) {
    out.u64("input_command.ordinal", ordinal);
    match command {
        Command::SpawnSquad { director_id, tier } => {
            out.u8("input_command.kind", 0);
            out.u8("input_command.director", *director_id);
            out.u8("input_command.tier", *tier);
        }
        Command::SpawnSquadMax { director_id, tier } => {
            out.u8("input_command.kind", 1);
            out.u8("input_command.director", *director_id);
            out.u8("input_command.tier", *tier);
        }
        Command::UpgradeDirectorGrade { director_id, grade_type } => {
            out.u8("input_command.kind", 2);
            out.u8("input_command.director", *director_id);
            out.u8("input_command.grade", *grade_type);
        }
        Command::UpgradeDirectorGradeMax { director_id, grade_type } => {
            out.u8("input_command.kind", 3);
            out.u8("input_command.director", *director_id);
            out.u8("input_command.grade", *grade_type);
        }
        Command::BossMove { direction } => {
            out.u8("input_command.kind", 4);
            net(out, "input_command.direction", *direction);
        }
        Command::BossDash { target_dir } => {
            out.u8("input_command.kind", 5);
            net(out, "input_command.direction", *target_dir);
        }
        Command::JoinBoss { player_id, name, skin, ready } => {
            out.u8("input_command.kind", 6);
            out.u8("input_command.player", *player_id);
            out.text("input_command.name", name);
            out.u8("input_command.skin", *skin);
            out.flag("input_command.ready", *ready);
        }
        Command::BossInput { player_id, move_dir, aim_dir, dash_pressed } => {
            out.u8("input_command.kind", 7);
            out.u8("input_command.player", *player_id);
            net(out, "input_command.move", *move_dir);
            net(out, "input_command.aim", *aim_dir);
            out.flag("input_command.dash", *dash_pressed);
        }
        Command::DisconnectBoss { player_id } => {
            out.u8("input_command.kind", 8);
            out.u8("input_command.player", *player_id);
        }
        Command::PlaceStructure { director_id, structure_type, pos } => {
            out.u8("input_command.kind", 9);
            out.u8("input_command.director", *director_id);
            out.u8("input_command.structure_type", *structure_type);
            net(out, "input_command.pos", *pos);
        }
        Command::SetMobPage { director_id, page } => {
            out.u8("input_command.kind", 10);
            out.u8("input_command.director", *director_id);
            out.u8("input_command.page", *page);
        }
        Command::TogglePause { player_id, paused } => {
            out.u8("input_command.kind", 11);
            out.u8("input_command.player", *player_id);
            out.flag("input_command.paused", *paused);
        }
        Command::SelectPerk { player_id, choice_index } => {
            out.u8("input_command.kind", 12);
            out.u8("input_command.player", *player_id);
            out.u8("input_command.choice_index", *choice_index);
        }
        Command::RemoteAction { player_id, action_id, action } => {
            out.u8("input_command.kind", 13);
            out.u8("input_command.player", *player_id);
            out.u64("input_command.action_id", *action_id);
            match action {
                PlayerAction::Dash { move_dir, aim_dir } => {
                    out.u8("input_command.action", 0);
                    net(out, "input_command.move", *move_dir);
                    net(out, "input_command.aim", *aim_dir);
                }
                PlayerAction::SelectPerk { choice_index, offer } => {
                    out.u8("input_command.action", 1);
                    out.u8("input_command.choice_index", *choice_index);
                    out.u64("input_command.offer", *offer);
                }
                PlayerAction::Pause { paused } => {
                    out.u8("input_command.action", 2);
                    out.flag("input_command.paused", *paused);
                }
            }
        }
        Command::RestartGame => out.u8("input_command.kind", 14),
    }
}

