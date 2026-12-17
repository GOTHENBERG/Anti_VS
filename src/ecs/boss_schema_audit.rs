//! Opt-in compile-time contract for the authoritative BossTable.
//!
//! Expected names/order/type tokens are the checked-in snapshot of
//! docs/architecture/data.toml, storage.BossTable.column_root_types.
//! Registry input SHA-256:
//!     e2160484267ad7bc5e781b7c528db45570b66ae4e1794007001688c2fb82a7ae
//! Projection SHA-256 (compact JSON of ordered [name, type] pairs):
//!     1f3c4f2e8742910f61cbcccae31ef048f7ab1b528fed6554fecd9ff4e835db0b
//! Copy/borrow roles are separately pinned. Editing TOML does not refresh this
//! literal; review and refresh the snapshot when updating the registry.

use super::{BossMut, BossRef, BossTable};
use crate::ecs::{
    components::{combat::*, inventory::*},
    table,
    world::{self, BossPlayerState, PlayerId},
};
use glam::Vec2;
use std::collections::VecDeque;

const _: () = {
    const fn same(actual: &str, compact: &str) -> bool {
        let a = actual.as_bytes();
        let b = compact.as_bytes();
        let (mut i, mut j) = (0usize, 0usize);
        while i < a.len() {
            let ch = a[i];
            i += 1;
            if ch == b' ' || ch == b'\t' || ch == b'\r' || ch == b'\n' { continue; }
            if j == b.len() || ch != b[j] { return false; }
            j += 1;
        }
        j == b.len()
    }
    let (names, resource, actual) = BossTable::__S013_SHAPE;
    let required = ["BossTable", "BossPlayerState", "BossRef", "BossMut", "BossIterMut"];
    let mut i = 0usize;
    while i < required.len() {
        assert!(same(names[i], required[i]), "S013 wrong table/entity/view/iterator");
        i += 1;
    }
    assert!(resource.is_empty(), "S013 unsupported resource arm");
    let expected = [
        ("id", "PlayerId", false),
        ("boss_pos", "Vec2", false),
        ("boss_vel", "Vec2", false),
        ("boss_facing", "Vec2", false),
        ("boss_skin", "u8", false),
        ("boss_dash_cooldown", "f32", false),
        ("boss_invulnerable_timer", "f32", false),
        ("boss_policy_think_ticks", "u32", false),
        ("boss_policy_has_cached_action", "bool", false),
        ("boss_policy_move_dir", "Vec2", false),
        ("boss_policy_move_mag", "f32", false),
        ("boss_policy_dash", "bool", false),
        ("boss_policy_dash_dir", "Vec2", false),
        ("boss_policy_rest", "bool", false),
        ("boss_still_time", "f32", false),
        ("boss_damage_taken_timer", "f32", false),
        ("boss_mushroom_still_time", "f32", false),
        ("boss_poison_timer", "f32", false),
        ("boss_poison_dps", "f32", false),
        ("blade_squall_angle", "f32", false),
        ("light_bastion_angle", "f32", false),
        ("death_ray_active", "Option<(Vec2,Vec2,f32)>", false),
        ("revive_progress", "f32", false),
        ("revive_target_id", "Option<u8>", false),
        ("pending_level_ups", "usize", false),
        ("pending_relic_choices", "usize", false),
        ("human_controlled", "bool", false),
        ("perk_offer_id", "u64", false),
        ("input_move_dir", "Vec2", false),
        ("input_aim_dir", "Vec2", false),
        ("input_dash_pressed", "bool", false),
        ("accepted_remote_dash", "Option<crate::ecs::systems::tick::AcceptedRemoteDash>", false),
        ("boss_name", "String", true),
        ("boss_health", "Health", true),
        ("boss_resistances", "Resistances", true),
        ("boss_inventory", "BossInventory", true),
        ("level_up_options", "Option<Vec<crate::ecs::components::inventory::PerkChoice>>", true),
        ("waypoints", "VecDeque<Vec2>", true),
    ];
    assert!(actual.len() == expected.len(), "S013 wrong column count");
    let mut i = 0usize;
    while i < expected.len() {
        assert!(same(actual[i].0, expected[i].0), "S013 wrong field or column order");
        assert!(same(actual[i].1, expected[i].1), "S013 wrong type tokens");
        assert!(actual[i].2 == expected[i].2, "S013 wrong copy/borrow view");
        i += 1;
    }

    // Fully type-checked even when never called. No row/table constructors required.
    #[allow(dead_code)]
    fn typed<'a>(
        world: &world::World,
        table: &BossTable,
        entity: &BossPlayerState,
        view: &BossRef<'a>,
        edit: &BossMut<'a>,
    ) {
        trait Identity { type Actual; }
        impl<T> Identity for T { type Actual = T; }
        fn exact<T>(_: impl Identity<Actual = T>) {}
        exact::<&world::BossRoster>(&world.bosses);
        exact::<&BossTable>(&world.bosses);

        macro_rules! field {
            ($name:ident, $ty:ty, $read:ty) => {
                exact::<&table::Column<$ty>>(&table.$name);
                exact::<&$ty>(&entity.$name);
                exact::<&$read>(&view.$name);
                exact::<&&'a mut $ty>(&edit.$name);
            };
        }
        field!(id, PlayerId, PlayerId);
        field!(boss_pos, Vec2, Vec2);
        field!(boss_vel, Vec2, Vec2);
        field!(boss_facing, Vec2, Vec2);
        field!(boss_skin, u8, u8);
        field!(boss_dash_cooldown, f32, f32);
        field!(boss_invulnerable_timer, f32, f32);
        field!(boss_policy_think_ticks, u32, u32);
        field!(boss_policy_has_cached_action, bool, bool);
        field!(boss_policy_move_dir, Vec2, Vec2);
        field!(boss_policy_move_mag, f32, f32);
        field!(boss_policy_dash, bool, bool);
        field!(boss_policy_dash_dir, Vec2, Vec2);
        field!(boss_policy_rest, bool, bool);
        field!(boss_still_time, f32, f32);
        field!(boss_damage_taken_timer, f32, f32);
        field!(boss_mushroom_still_time, f32, f32);
        field!(boss_poison_timer, f32, f32);
        field!(boss_poison_dps, f32, f32);
        field!(blade_squall_angle, f32, f32);
        field!(light_bastion_angle, f32, f32);
        field!(death_ray_active, Option<(Vec2, Vec2, f32)>, Option<(Vec2, Vec2, f32)>);
        field!(revive_progress, f32, f32);
        field!(revive_target_id, Option<u8>, Option<u8>);
        field!(pending_level_ups, usize, usize);
        field!(pending_relic_choices, usize, usize);
        field!(human_controlled, bool, bool);
        field!(perk_offer_id, u64, u64);
        field!(input_move_dir, Vec2, Vec2);
        field!(input_aim_dir, Vec2, Vec2);
        field!(input_dash_pressed, bool, bool);
        field!(accepted_remote_dash, Option<crate::ecs::systems::tick::AcceptedRemoteDash>, Option<crate::ecs::systems::tick::AcceptedRemoteDash>);
        field!(boss_name, String, &'a String);
        field!(boss_health, Health, &'a Health);
        field!(boss_resistances, Resistances, &'a Resistances);
        field!(boss_inventory, BossInventory, &'a BossInventory);
        field!(level_up_options, Option<Vec<crate::ecs::components::inventory::PerkChoice>>, &'a Option<Vec<crate::ecs::components::inventory::PerkChoice>>);
        field!(waypoints, VecDeque<Vec2>, &'a VecDeque<Vec2>);
        let BossTable {
            id: _, boss_pos: _, boss_vel: _,
            boss_facing: _, boss_skin: _, boss_dash_cooldown: _,
            boss_invulnerable_timer: _, boss_policy_think_ticks: _, boss_policy_has_cached_action: _,
            boss_policy_move_dir: _, boss_policy_move_mag: _, boss_policy_dash: _,
            boss_policy_dash_dir: _, boss_policy_rest: _, boss_still_time: _,
            boss_damage_taken_timer: _, boss_mushroom_still_time: _, boss_poison_timer: _,
            boss_poison_dps: _, blade_squall_angle: _, light_bastion_angle: _,
            death_ray_active: _, revive_progress: _, revive_target_id: _,
            pending_level_ups: _, pending_relic_choices: _, human_controlled: _,
            perk_offer_id: _, input_move_dir: _, input_aim_dir: _,
            input_dash_pressed: _, accepted_remote_dash: _, boss_name: _,
            boss_health: _, boss_resistances: _, boss_inventory: _,
            level_up_options: _, waypoints: _,
        } = table;
        let BossPlayerState {
            id: _, boss_pos: _, boss_vel: _,
            boss_facing: _, boss_skin: _, boss_dash_cooldown: _,
            boss_invulnerable_timer: _, boss_policy_think_ticks: _, boss_policy_has_cached_action: _,
            boss_policy_move_dir: _, boss_policy_move_mag: _, boss_policy_dash: _,
            boss_policy_dash_dir: _, boss_policy_rest: _, boss_still_time: _,
            boss_damage_taken_timer: _, boss_mushroom_still_time: _, boss_poison_timer: _,
            boss_poison_dps: _, blade_squall_angle: _, light_bastion_angle: _,
            death_ray_active: _, revive_progress: _, revive_target_id: _,
            pending_level_ups: _, pending_relic_choices: _, human_controlled: _,
            perk_offer_id: _, input_move_dir: _, input_aim_dir: _,
            input_dash_pressed: _, accepted_remote_dash: _, boss_name: _,
            boss_health: _, boss_resistances: _, boss_inventory: _,
            level_up_options: _, waypoints: _,
        } = entity;
        let BossRef {
            id: _, boss_pos: _, boss_vel: _,
            boss_facing: _, boss_skin: _, boss_dash_cooldown: _,
            boss_invulnerable_timer: _, boss_policy_think_ticks: _, boss_policy_has_cached_action: _,
            boss_policy_move_dir: _, boss_policy_move_mag: _, boss_policy_dash: _,
            boss_policy_dash_dir: _, boss_policy_rest: _, boss_still_time: _,
            boss_damage_taken_timer: _, boss_mushroom_still_time: _, boss_poison_timer: _,
            boss_poison_dps: _, blade_squall_angle: _, light_bastion_angle: _,
            death_ray_active: _, revive_progress: _, revive_target_id: _,
            pending_level_ups: _, pending_relic_choices: _, human_controlled: _,
            perk_offer_id: _, input_move_dir: _, input_aim_dir: _,
            input_dash_pressed: _, accepted_remote_dash: _, boss_name: _,
            boss_health: _, boss_resistances: _, boss_inventory: _,
            level_up_options: _, waypoints: _, row_lifetime: _,
        } = view;
        let BossMut {
            id: _, boss_pos: _, boss_vel: _,
            boss_facing: _, boss_skin: _, boss_dash_cooldown: _,
            boss_invulnerable_timer: _, boss_policy_think_ticks: _, boss_policy_has_cached_action: _,
            boss_policy_move_dir: _, boss_policy_move_mag: _, boss_policy_dash: _,
            boss_policy_dash_dir: _, boss_policy_rest: _, boss_still_time: _,
            boss_damage_taken_timer: _, boss_mushroom_still_time: _, boss_poison_timer: _,
            boss_poison_dps: _, blade_squall_angle: _, light_bastion_angle: _,
            death_ray_active: _, revive_progress: _, revive_target_id: _,
            pending_level_ups: _, pending_relic_choices: _, human_controlled: _,
            perk_offer_id: _, input_move_dir: _, input_aim_dir: _,
            input_dash_pressed: _, accepted_remote_dash: _, boss_name: _,
            boss_health: _, boss_resistances: _, boss_inventory: _,
            level_up_options: _, waypoints: _,
        } = edit;
    }
};
