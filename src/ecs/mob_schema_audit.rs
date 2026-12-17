//! Opt-in proof for the two physical groups owned by World.mobs. Neither the
//! order of MobRef's fields nor that of MobEntity defines the column order.
//! This does not check the guest projection, slot lifetime, or write schedules.
//!
//! The audit example reads the same mob_contract! fields with syn. Each views
//! annotation states the actual MobRef / MobMut field types, not permission
//! for a system to write. In particular, MobMut.pos and MobMut.id are values.

use super::{MobMut, MobRef, MobTable, SimulationColumns, VisibleMobs};
use crate::ecs::{
    components::combat::{Health, Resistances, StatusEffects},
    world::{MobEntity, World},
};
use glam::Vec2;

// Called by columns! beside the Vec fields, with the same metavariables.
macro_rules! declare_shape {
    ($table:ident; $($field:ident: $ty:ty),+) => {
        impl $table {
            const __S013_MOB_SHAPE: &'static [(&'static str, &'static str)] = &[
                $((stringify!($field), stringify!($ty)),)+
            ];
        }
    };
}
pub(super) use declare_shape;

trait Identity { type Actual; }
impl<T> Identity for T { type Actual = T; }
fn exact<T>(_: impl Identity<Actual = T>) {}

// Compare the declared spelling as well as the real noncoercing types below.
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);
    loop {
        while i < a.len() && a[i].is_ascii_whitespace() { i += 1; }
        while j < b.len() && b[j].is_ascii_whitespace() { j += 1; }
        if i == a.len() || j == b.len() { return i == a.len() && j == b.len(); }
        if a[i] != b[j] { return false; }
        i += 1;
        j += 1;
    }
}

macro_rules! view_type {
    (value,  $a:lifetime, $ty:ty) => { $ty };
    (shared, $a:lifetime, $ty:ty) => { &$a $ty };
    (unique, $a:lifetime, $ty:ty) => { &$a mut $ty };
}

macro_rules! mob_contract {
    ($($slot:ident: $group:ident {
        $(#[views($read:ident, $edit:ident)] $field:ident: $ty:ty,)+
    })+) => {
        const _: () = {
            $(
                let actual = $group::__S013_MOB_SHAPE;
                let expected = [$( (stringify!($field), stringify!($ty)), )+];
                assert!(actual.len() == expected.len(), concat!(stringify!($group), ": column count"));
                let mut i = 0;
                while i < expected.len() {
                    assert!(same(actual[i].0, expected[i].0), concat!(stringify!($group), ": column order"));
                    assert!(same(actual[i].1, expected[i].1), concat!(stringify!($group), ": column type"));
                    i += 1;
                }
            )+
            #[allow(dead_code)]
            fn typed<'a>(
                world: &World, table: &MobTable, entity: &MobEntity,
                row: &MobRef<'a>, edit: &MobMut<'a>,
            ) {
                exact::<&MobTable>(&world.mobs);
                let MobTable { $($slot: _,)+ } = table;
                let MobEntity { $($($field: _,)+)+ } = entity;
                let MobRef { $($($field: _,)+)+ } = row;
                let MobMut { $($($field: _,)+)+ } = edit;
                $(
                    exact::<&$group>(&table.$slot);
                    let $group { $($field: _,)+ } = &table.$slot;
                    $(
                        exact::<&Vec<$ty>>(&table.$slot.$field);
                        exact::<&$ty>(&entity.$field);
                        exact::<&view_type!($read, 'a, $ty)>(&row.$field);
                        exact::<&view_type!($edit, 'a, $ty)>(&edit.$field);
                    )+
                )+
            }
        };
    };
}

mob_contract! {
    visible: VisibleMobs {
        #[views(value, value)] id: usize,
        #[views(value, value)] target_boss_id: Option<u8>,
        #[views(value, value)] pos: Vec2,
        #[views(value, unique)] vel: Vec2,
        #[views(shared, unique)] health: Health,
        #[views(shared, unique)] status: StatusEffects,
        #[views(value, value)] tier: u8,
        #[views(value, unique)] radius: f32,
        #[views(value, value)] is_undead: bool,
        #[views(value, value)] is_elite: bool,
        #[views(value, value)] is_hero: bool,
        #[views(value, unique)] hero_enrage_timer: f32,
    }
    simulation: SimulationColumns {
        #[views(value, unique)] speed: f32,
        #[views(shared, unique)] resistances: Resistances,
        #[views(value, value)] damage: f32,
        #[views(value, value)] knockback_immune: bool,
        #[views(value, unique)] knockback_vel: Vec2,
        #[views(value, unique)] attack_timer: f32,
        #[views(value, unique)] hero_skill_timers: [f32; 4],
        #[views(value, unique)] attack_count: u32,
        #[views(value, unique)] has_duplicated: bool,
        #[views(value, value)] owner_hero_id: Option<usize>,
        #[views(value, unique)] last_hit_boss_id: Option<u8>,
    }
}
