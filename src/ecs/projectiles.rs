use super::components::combat::{DamageType, Faction};
use super::components::inventory::WeaponType;
use super::world::ProjectileEntity;
use glam::Vec2;

super::table::packed_table! {
    ProjectileTable, ProjectileEntity, ProjectileRef, ProjectileMut, ProjectileIterMut {
        copy {
            id: usize,
            pos: Vec2,
            prev_pos: Vec2,
            vel: Vec2,
            damage: f32,
            damage_type: DamageType,
            armor_penetration: f32,
            lifetime: f32,
            radius: f32,
            pierce: u8,
            faction: Faction,
            owner_boss_id: Option<u8>,
            source_weapon: Option<WeaponType>,
            homing_strength: f32,
        }
        borrow {}
    }
}
