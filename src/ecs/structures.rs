use super::components::combat::*;
use super::world::StructureEntity;
use glam::Vec2;

super::table::packed_table! {
    StructureTable, StructureEntity, StructureRef, StructureMut, StructureIterMut {
        copy {
            id: usize,
            pos: Vec2,
            faction: Faction,
            radius: f32,
            structure_type: u8,
            pulse_timer: f32,
            spawn_timer: f32,
            lifetime: f32,
            max_lifetime: f32,
            is_active: bool,
            state_timer: f32,
        }
        borrow {
            health: Health,
            resistances: Resistances,
        }
    }
}

impl StructureTable {
    /// Preserve the order of surviving slots and run the structure-specific
    /// death handler only after the health-only gate.
    pub(crate) fn retain_live_or(&mut self, mut keep_dead: impl FnMut(&mut Self, usize) -> bool) {
        self.retain_slots(|table, slot| table.health[slot].is_alive() || keep_dead(table, slot));
    }

    /// Live altar slots in stable table order. Types and health are the only
    /// columns touched until a caller actually needs geometry or ownership.
    pub(crate) fn living_altar_slots(&self) -> impl Iterator<Item = usize> + '_ {
        self.structure_type.iter().enumerate().filter_map(|(slot, &kind)| {
            (crate::content::structures::is_altar_structure_type(kind)
                && self.health[slot].is_alive()).then_some(slot)
        })
    }
}
