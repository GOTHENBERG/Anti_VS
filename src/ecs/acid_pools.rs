use super::world::AcidPoolEntity;
use glam::Vec2;

super::table::packed_table! {
    AcidPoolTable, AcidPoolEntity, AcidPoolRef, AcidPoolMut, AcidPoolIterMut {
        copy {
            id: usize,
            pos: Vec2,
            radius: f32,
            lifetime: f32,
            dps: f32,
            corrosive: bool,
            is_director_source: bool, // Принадлежит ли Директору (дамажит босса,
            owner_boss_id: Option<u8>,
        }
        borrow {
        }
        resource { next_id: usize = 1, }
        prepare |table, pool| {
            let mut pool = pool;
            pool.id = table.next_id;
            table.next_id = table.next_id.checked_add(1).expect("acid pool ID exhausted");
            pool
        }
    }
}

#[cfg(feature = "state-observer")]
impl AcidPoolTable {
    pub(crate) fn observer_next_id(&self) -> usize { self.next_id }
}

// This audit needs child access to the table-private next_id, not wider visibility.
#[cfg(feature = "architecture-audit")]
#[path = "packed_schema_audit.rs"]
mod packed_schema_audit;
