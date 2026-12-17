//! Compiler half of the six additional authoritative packed_table! declarations.
//! BossTable keeps its original independent witness. MobTable uses columns!, not
//! packed_table!, and the guest projection is deliberately outside this check.
//!
//! The local audit example reads the same packed_contract! invocations with syn.
//! Its --packed mode compares ordered column roots, not nested gameplay fields.
//! Copy/borrow roles and the concrete World field type are checked here, not
//! inferred from the registry. The parent is acid_pools so the separate private
//! next_id singleton can be checked without exposing it to other game modules.

use crate::ecs::{
    components::{
        combat::{DamageType, Faction, Health, Resistances},
        inventory::WeaponType,
    },
    table::Column,
    world,
};
use glam::Vec2;

// Unlike an assignment or a coercing argument, this requires the reference's
// actual type to resolve to the requested T (aliases still denote one type).
trait Identity { type Actual; }
impl<T> Identity for T { type Actual = T; }
fn exact<T>(_: impl Identity<Actual = T>) {}

// Only for the fixed identifier and type tokens below. Real type identity is
// checked separately; this string comparison catches spelling/role drift.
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

macro_rules! packed_contract {
    (
        $slot:ident: $table:ident, $entity:ident, $row:ident, $edit:ident, $iter:ident;
        copy { $($c:ident: $ct:ty,)+ }
        borrow { $($b:ident: $bt:ty,)* }
        resource { $($r:ident: $rt:ty,)? }
    ) => {
        const _: () = {
            use crate::ecs::$slot::{$table, $row, $edit};

            let (names, owners, actual) = $table::__S013_SHAPE;
            let declared = [stringify!($table), stringify!($entity), stringify!($row),
                            stringify!($edit), stringify!($iter)];
            let mut i = 0;
            while i < declared.len() {
                assert!(same(names[i], declared[i]), concat!(stringify!($table), ": shape identity"));
                i += 1;
            }
            // __S013_SHAPE records the prepare binder, not a column. Its
            // presence is checked here, and the resource itself is typed below.
            let resources: &[&str] = &[$(stringify!($r),)?];
            assert!(owners.len() == resources.len(), concat!(stringify!($table), ": resource arm"));
            let expected = [
                $((stringify!($c), stringify!($ct), false),)+
                $((stringify!($b), stringify!($bt), true),)*
            ];
            assert!(actual.len() == expected.len(), concat!(stringify!($table), ": column count"));
            let mut i = 0;
            while i < expected.len() {
                assert!(same(actual[i].0, expected[i].0), concat!(stringify!($table), ": column order"));
                assert!(same(actual[i].1, expected[i].1), concat!(stringify!($table), ": column type"));
                assert!(actual[i].2 == expected[i].2, concat!(stringify!($table), ": column role"));
                i += 1;
            }

            // Rust checks this body without constructing or running the game.
            #[allow(dead_code)]
            fn typed<'a>(
                world: &world::World, table: &$table, entity: &world::$entity,
                row: &$row<'a>, edit: &$edit<'a>,
            ) {
                exact::<&$table>(&world.$slot);
                let $table { $($c: _,)+ $($b: _,)* $($r: _,)? } = table;
                let $row { $($c: _,)+ $($b: _,)* row_lifetime: _ } = row;
                let $edit { $($c: _,)+ $($b: _,)* } = edit;
                $(
                    exact::<&Column<$ct>>(&table.$c);
                    exact::<&$ct>(&entity.$c);
                    exact::<&$ct>(&row.$c);
                    exact::<&&'a mut $ct>(&edit.$c);
                )+
                $(
                    exact::<&Column<$bt>>(&table.$b);
                    exact::<&$bt>(&entity.$b);
                    exact::<&&'a $bt>(&row.$b);
                    exact::<&&'a mut $bt>(&edit.$b);
                )*
                $(exact::<&$rt>(&table.$r);)?
            }
        };
    };
}

packed_contract! {
    acid_pools: AcidPoolTable, AcidPoolEntity, AcidPoolRef, AcidPoolMut, AcidPoolIterMut;
    copy {
        id: usize,
        pos: Vec2,
        radius: f32,
        lifetime: f32,
        dps: f32,
        corrosive: bool,
        is_director_source: bool,
        owner_boss_id: Option<u8>,
    }
    borrow {}
    resource { next_id: usize, }
}

packed_contract! {
    black_holes: BlackHoleTable, BlackHoleEntity, BlackHoleRef, BlackHoleMut, BlackHoleIterMut;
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
    borrow {}
    resource {}
}

packed_contract! {
    directors: DirectorTable, DirectorState, DirectorRef, DirectorMut, DirectorIterMut;
    copy {
        id: u8,
        points: f32,
        income_rate: f32,
        total_points_spent: f32,
        income_timer: f32,
        squad_cooldowns: [f32; 16],
        altar_cooldown: f32,
        altar_max_cooldown: f32,
        altar_tier_cooldowns: [f32; 15],
        wall_cooldown: f32,
        wall_max_cooldown: f32,
        time_since_last_spawn: f32,
        total_mobs_spawned: usize,
        mob_page: u8,
        grade_fury: u32,
        grade_carapace: u32,
        grade_pestilence: u32,
        hero_cooldown: f32,
        hero_max_cooldown: f32,
    }
    borrow {}
    resource {}
}

packed_contract! {
    gems: GemTable, SoulGemEntity, GemRef, GemMut, GemIterMut;
    copy {
        id: usize,
        pos: Vec2,
        xp_value: f32,
        is_magnet: bool,
    }
    borrow {}
    resource {}
}

packed_contract! {
    projectiles: ProjectileTable, ProjectileEntity, ProjectileRef, ProjectileMut, ProjectileIterMut;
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
    resource {}
}

packed_contract! {
    structures: StructureTable, StructureEntity, StructureRef, StructureMut, StructureIterMut;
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
    resource {}
}
