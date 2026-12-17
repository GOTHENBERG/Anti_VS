use super::world::BlackHoleEntity;
use glam::Vec2;

super::table::packed_table! {
    BlackHoleTable, BlackHoleEntity, BlackHoleRef, BlackHoleMut, BlackHoleIterMut {
        copy {
            id: usize,
            owner_id: usize,
            center_pos: Vec2,
            radius: f32,
            orbit_angle: f32,
            orbit_dist: f32,
            orbit_speed: f32,
            duration: f32,
            is_active: bool,
            spin_angle: f32,
        }
        borrow {
        }
    }
}
