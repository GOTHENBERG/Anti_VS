//! Packed component columns for authoritative mobs and their visible projection.
use glam::Vec2;
use rayon::prelude::*;

use super::components::combat::{Health, Resistances, StatusEffects};
use super::world::MobEntity;
#[cfg(feature = "architecture-audit")] #[path = "mob_schema_audit.rs"] mod mob_schema_audit;
// Keep structural operations on every column in the same order.
macro_rules! columns {
    ($visibility:vis struct $table:ident { $($field:ident: $component:ty),+ $(,)? }) => {
        #[derive(Default)]
        $visibility struct $table {
            $($field: Vec<$component>,)+
        }
        #[cfg(feature = "architecture-audit")] mob_schema_audit::declare_shape!($table; $($field: $component),+);
        impl $table {
            fn reserve_columns(&mut self, additional: usize) {
                $(self.$field.reserve(additional);)+
            }

            fn truncate_columns(&mut self, len: usize) {
                $(self.$field.truncate(len);)+
            }

            fn swap_columns(&mut self, a: usize, b: usize) {
                $(self.$field.swap(a, b);)+
            }

            fn check_lengths(&self, len: usize) {
                $(debug_assert_eq!(self.$field.len(), len, stringify!($field));)+
            }

            fn column_capacity_bytes(&self) -> usize {
                0 $(+ self.$field.capacity() * size_of::<$component>())+
            }
        }
    };
}

columns! {
    pub struct VisibleMobs {
        id: usize,
        target_boss_id: Option<u8>,
        pos: Vec2,
        vel: Vec2,
        health: Health,
        status: StatusEffects,
        tier: u8,
        radius: f32,
        is_undead: bool,
        is_elite: bool,
        is_hero: bool,
        hero_enrage_timer: f32,
    }
}

/// A single visible row used by spawn and snapshot decoding.
pub struct VisibleMob {
    pub id: usize,
    pub target_boss_id: Option<u8>,
    pub pos: Vec2,
    pub vel: Vec2,
    pub health: Health,
    pub status: StatusEffects,
    pub tier: u8,
    pub radius: f32,
    pub is_undead: bool,
    pub is_elite: bool,
    pub is_hero: bool,
    pub hero_enrage_timer: f32,
}

#[derive(Clone, Copy)]
pub struct VisibleMobRef<'a> {
    pub id: usize,
    pub target_boss_id: Option<u8>,
    pub pos: Vec2,
    pub vel: Vec2,
    pub health: &'a Health,
    pub status: &'a StatusEffects,
    pub tier: u8,
    pub radius: f32,
    pub is_undead: bool,
    pub is_elite: bool,
    pub is_hero: bool,
    pub hero_enrage_timer: f32,
}

impl VisibleMobs {
    pub fn len(&self) -> usize {
        self.id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.id.is_empty()
    }

    pub fn reserve(&mut self, additional: usize) {
        self.reserve_columns(additional);
    }

    pub fn clear(&mut self) {
        self.truncate_columns(0);
    }

    pub fn push(&mut self, mob: VisibleMob) {
        self.reserve(1);
        self.push_reserved(mob);
        self.check_lengths(self.len());
    }

    fn push_reserved(&mut self, mob: VisibleMob) {
        self.id.push(mob.id);
        self.target_boss_id.push(mob.target_boss_id);
        self.pos.push(mob.pos);
        self.vel.push(mob.vel);
        self.health.push(mob.health);
        self.status.push(mob.status);
        self.tier.push(mob.tier);
        self.radius.push(mob.radius);
        self.is_undead.push(mob.is_undead);
        self.is_elite.push(mob.is_elite);
        self.is_hero.push(mob.is_hero);
        self.hero_enrage_timer.push(mob.hero_enrage_timer);
    }

    pub fn positions(&self) -> &[Vec2] {
        &self.pos
    }

    pub(crate) fn velocities(&self) -> &[Vec2] {
        &self.vel
    }

    pub(crate) fn health(&self) -> &[Health] {
        &self.health
    }

    pub fn positions_mut(&mut self) -> &mut [Vec2] {
        &mut self.pos
    }

    pub fn ids(&self) -> &[usize] {
        &self.id
    }

    pub fn radii(&self) -> &[f32] {
        &self.radius
    }

    pub fn tiers(&self) -> &[u8] {
        &self.tier
    }

    #[cfg(feature = "sensor-ablation")]
    pub(crate) fn hero_flags(&self) -> &[bool] {
        &self.is_hero
    }

    pub(crate) fn elite_flags(&self) -> &[bool] {
        &self.is_elite
    }

    pub fn any_live_hero(&self) -> bool {
        self.is_hero
            .iter()
            .zip(&self.health)
            .any(|(&hero, health)| hero && health.is_alive())
    }

    #[inline]
    pub fn get(&self, slot: usize) -> Option<VisibleMobRef<'_>> {
        (slot < self.len()).then(|| self.row(slot))
    }

    #[inline]
    pub fn row(&self, slot: usize) -> VisibleMobRef<'_> {
        VisibleMobRef {
            id: self.id[slot],
            target_boss_id: self.target_boss_id[slot],
            pos: self.pos[slot],
            vel: self.vel[slot],
            health: &self.health[slot],
            status: &self.status[slot],
            tier: self.tier[slot],
            radius: self.radius[slot],
            is_undead: self.is_undead[slot],
            is_elite: self.is_elite[slot],
            is_hero: self.is_hero[slot],
            hero_enrage_timer: self.hero_enrage_timer[slot],
        }
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = VisibleMobRef<'_>> + Clone {
        (0..self.len()).map(|slot| self.row(slot))
    }
}

columns! {
    struct SimulationColumns {
        speed: f32,
        resistances: Resistances,
        damage: f32,
        knockback_immune: bool,
        knockback_vel: Vec2,
        attack_timer: f32,
        hero_skill_timers: [f32; 4],
        attack_count: u32,
        has_duplicated: bool,
        owner_hero_id: Option<usize>,
        last_hit_boss_id: Option<u8>,
    }
}

/// Packed in spawn order. Only this table can change the length or order of its columns.
#[derive(Default)]
pub struct MobTable {
    visible: VisibleMobs,
    simulation: SimulationColumns,
}

#[derive(Debug)]
pub struct MobRef<'a> {
    pub id: usize,
    pub target_boss_id: Option<u8>,
    pub pos: Vec2,
    pub vel: Vec2,
    pub speed: f32,
    pub health: &'a Health,
    pub resistances: &'a Resistances,
    pub status: &'a StatusEffects,
    pub damage: f32,
    pub tier: u8,
    pub radius: f32,
    pub is_undead: bool,
    pub is_elite: bool,
    pub knockback_immune: bool,
    pub knockback_vel: Vec2,
    pub attack_timer: f32,
    pub is_hero: bool,
    pub hero_enrage_timer: f32,
    pub hero_skill_timers: [f32; 4],
    pub attack_count: u32,
    pub has_duplicated: bool,
    pub owner_hero_id: Option<usize>,
    pub last_hit_boss_id: Option<u8>,
}

pub struct MobMut<'a> {
    pub id: usize,
    pub target_boss_id: Option<u8>,
    pub pos: Vec2,
    pub vel: &'a mut Vec2,
    pub speed: &'a mut f32,
    pub health: &'a mut Health,
    pub resistances: &'a mut Resistances,
    pub status: &'a mut StatusEffects,
    pub damage: f32,
    pub tier: u8,
    pub radius: &'a mut f32,
    pub is_undead: bool,
    pub is_elite: bool,
    pub knockback_immune: bool,
    pub knockback_vel: &'a mut Vec2,
    pub attack_timer: &'a mut f32,
    pub is_hero: bool,
    pub hero_enrage_timer: &'a mut f32,
    pub hero_skill_timers: &'a mut [f32; 4],
    pub attack_count: &'a mut u32,
    pub has_duplicated: &'a mut bool,
    pub owner_hero_id: Option<usize>,
    pub last_hit_boss_id: &'a mut Option<u8>,
}

/// Column view for a geometric hazard that reads position/radius and changes HP only.
pub(super) struct MobHealthGeometry<'a> {
    pub positions: &'a [Vec2],
    pub radii: &'a [f32],
    pub health: &'a mut [Health],
}

/// Ranged attack inputs in slot order; only the attack timer is writable.
pub(super) struct MobAttackColumns<'a> {
    pub tiers: &'a [u8],
    pub health: &'a [Health],
    pub timers: &'a mut [f32],
    pub positions: &'a [Vec2],
    pub targets: &'a [Option<u8>],
}

impl MobTable {
    pub fn with_capacity(capacity: usize) -> Self {
        let mut table = Self::default();
        table.reserve(capacity);
        table
    }

    pub fn len(&self) -> usize {
        self.visible.len()
    }

    pub fn is_empty(&self) -> bool {
        self.visible.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.visible.id.capacity()
    }

    pub fn capacity_bytes(&self) -> usize {
        self.visible.column_capacity_bytes() + self.simulation.column_capacity_bytes()
    }

    pub fn reserve(&mut self, additional: usize) {
        self.visible.reserve_columns(additional);
        self.simulation.reserve_columns(additional);
    }

    pub fn push(&mut self, mob: MobEntity) {
        self.reserve(1);
        self.visible.push_reserved(VisibleMob {
            id: mob.id,
            target_boss_id: mob.target_boss_id,
            pos: mob.pos,
            vel: mob.vel,
            health: mob.health,
            status: mob.status,
            tier: mob.tier,
            radius: mob.radius,
            is_undead: mob.is_undead,
            is_elite: mob.is_elite,
            is_hero: mob.is_hero,
            hero_enrage_timer: mob.hero_enrage_timer,
        });
        self.simulation.speed.push(mob.speed);
        self.simulation.resistances.push(mob.resistances);
        self.simulation.damage.push(mob.damage);
        self.simulation.knockback_immune.push(mob.knockback_immune);
        self.simulation.knockback_vel.push(mob.knockback_vel);
        self.simulation.attack_timer.push(mob.attack_timer);
        self.simulation
            .hero_skill_timers
            .push(mob.hero_skill_timers);
        self.simulation.attack_count.push(mob.attack_count);
        self.simulation.has_duplicated.push(mob.has_duplicated);
        self.simulation.owner_hero_id.push(mob.owner_hero_id);
        self.simulation.last_hit_boss_id.push(mob.last_hit_boss_id);
        self.check_lengths();
    }

    fn check_lengths(&self) {
        self.visible.check_lengths(self.len());
        self.simulation.check_lengths(self.len());
    }

    pub fn clear(&mut self) {
        self.truncate(0);
    }

    pub fn truncate(&mut self, len: usize) {
        self.visible.truncate_columns(len);
        self.simulation.truncate_columns(len);
        self.check_lengths();
    }

    pub fn swap(&mut self, a: usize, b: usize) {
        self.visible.swap_columns(a, b);
        self.simulation.swap_columns(a, b);
    }

    /// Visitors see the old slot order. A dead row is consumed before that slot
    /// can be reused. The live prefix preserves the relative order of survivors.
    pub fn retain(&mut self, mut keep: impl FnMut(MobRef<'_>) -> bool) {
        self.retain_slots(|mobs, slot| keep(mobs.row(slot)));
    }

    /// Retire dead rows in their original order. Live rows only read health;
    /// the callback gets a full row just for drops and defeated effects.
    pub(crate) fn remove_dead_with(&mut self, mut defeated: impl FnMut(MobRef<'_>)) {
        self.retain_slots(|mobs, slot| {
            if mobs.visible.health[slot].is_alive() {
                true
            } else {
                defeated(mobs.row(slot));
                false
            }
        });
    }

    fn retain_slots(&mut self, mut keep: impl FnMut(&Self, usize) -> bool) {
        let mut write = 0;
        for read in 0..self.len() {
            if keep(self, read) {
                if write != read {
                    self.swap(write, read);
                }
                write += 1;
            }
        }
        self.truncate(write);
    }

    pub fn visible(&self) -> &VisibleMobs {
        &self.visible
    }

    pub fn positions_mut(&mut self) -> &mut [Vec2] {
        self.visible.positions_mut()
    }

    pub fn speeds(&self) -> &[f32] {
        &self.simulation.speed
    }

    pub fn resistances(&self) -> &[Resistances] {
        &self.simulation.resistances
    }

    pub fn tiers_mut(&mut self) -> &mut [u8] {
        &mut self.visible.tier
    }

    pub fn damage_mut(&mut self) -> &mut [f32] {
        &mut self.simulation.damage
    }

    pub(crate) fn has_hero_skills(&self, slot: usize) -> bool {
        self.visible.is_hero[slot]
            || (self.visible.tier[slot] == 17 && self.simulation.owner_hero_id[slot].is_some())
    }

    pub(super) fn health_geometry(&mut self) -> MobHealthGeometry<'_> {
        MobHealthGeometry {
            positions: &self.visible.pos,
            radii: &self.visible.radius,
            health: &mut self.visible.health,
        }
    }

    pub(super) fn attack_columns(&mut self) -> MobAttackColumns<'_> {
        MobAttackColumns {
            tiers: &self.visible.tier,
            health: &self.visible.health,
            timers: &mut self.simulation.attack_timer,
            positions: &self.visible.pos,
            targets: &self.visible.target_boss_id,
        }
    }

    pub fn resolve(&self, index: usize, id: usize) -> Option<usize> {
        let ids = self.visible.ids();
        if ids.get(index) == Some(&id) {
            Some(index)
        } else {
            ids.iter().position(|&candidate| candidate == id)
        }
    }

    #[inline(always)]
    pub fn get(&self, slot: usize) -> Option<MobRef<'_>> {
        (slot < self.len()).then(|| self.row(slot))
    }

    pub fn first(&self) -> Option<MobRef<'_>> {
        self.get(0)
    }

    #[inline(always)]
    pub fn row(&self, slot: usize) -> MobRef<'_> {
        MobRef {
            id: self.visible.id[slot],
            target_boss_id: self.visible.target_boss_id[slot],
            pos: self.visible.pos[slot],
            vel: self.visible.vel[slot],
            speed: self.simulation.speed[slot],
            health: &self.visible.health[slot],
            resistances: &self.simulation.resistances[slot],
            status: &self.visible.status[slot],
            damage: self.simulation.damage[slot],
            tier: self.visible.tier[slot],
            radius: self.visible.radius[slot],
            is_undead: self.visible.is_undead[slot],
            is_elite: self.visible.is_elite[slot],
            knockback_immune: self.simulation.knockback_immune[slot],
            knockback_vel: self.simulation.knockback_vel[slot],
            attack_timer: self.simulation.attack_timer[slot],
            is_hero: self.visible.is_hero[slot],
            hero_enrage_timer: self.visible.hero_enrage_timer[slot],
            hero_skill_timers: self.simulation.hero_skill_timers[slot],
            attack_count: self.simulation.attack_count[slot],
            has_duplicated: self.simulation.has_duplicated[slot],
            owner_hero_id: self.simulation.owner_hero_id[slot],
            last_hit_boss_id: self.simulation.last_hit_boss_id[slot],
        }
    }

    #[inline(always)]
    pub fn get_mut(&mut self, slot: usize) -> Option<MobMut<'_>> {
        (slot < self.len()).then(|| self.row_mut(slot))
    }

    #[inline(always)]
    pub fn row_mut(&mut self, slot: usize) -> MobMut<'_> {
        MobMut {
            id: self.visible.id[slot],
            target_boss_id: self.visible.target_boss_id[slot],
            pos: self.visible.pos[slot],
            vel: &mut self.visible.vel[slot],
            speed: &mut self.simulation.speed[slot],
            health: &mut self.visible.health[slot],
            resistances: &mut self.simulation.resistances[slot],
            status: &mut self.visible.status[slot],
            damage: self.simulation.damage[slot],
            tier: self.visible.tier[slot],
            radius: &mut self.visible.radius[slot],
            is_undead: self.visible.is_undead[slot],
            is_elite: self.visible.is_elite[slot],
            knockback_immune: self.simulation.knockback_immune[slot],
            knockback_vel: &mut self.simulation.knockback_vel[slot],
            attack_timer: &mut self.simulation.attack_timer[slot],
            is_hero: self.visible.is_hero[slot],
            hero_enrage_timer: &mut self.visible.hero_enrage_timer[slot],
            hero_skill_timers: &mut self.simulation.hero_skill_timers[slot],
            attack_count: &mut self.simulation.attack_count[slot],
            has_duplicated: &mut self.simulation.has_duplicated[slot],
            owner_hero_id: self.simulation.owner_hero_id[slot],
            last_hit_boss_id: &mut self.simulation.last_hit_boss_id[slot],
        }
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = MobRef<'_>> + Clone {
        (0..self.len()).map(|slot| self.row(slot))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_compaction_keeps_hero_state_and_status_owners() {
        let mut mobs = MobTable::with_capacity(2);
        mobs.retain(|_| unreachable!("empty table has no slots"));
        for id in 1..=7 {
            let mut mob = MobEntity::new_test(id, Vec2::splat(id as f32), 17);
            mob.target_boss_id = Some(id as u8);
            mob.owner_hero_id = Some(id + 20);
            mob.hero_skill_timers = [id as f32, 2.0, 3.0, 4.0];
            mob.hero_enrage_timer = id as f32 - 4.0;
            mob.attack_count = id as u32;
            mob.has_duplicated = id % 2 == 0;
            mob.is_hero = id % 2 == 1;
            mob.last_hit_boss_id = Some(1);
            mob.status.apply_burn_from(3.0, 2.0, Some(3));
            mob.status.apply_poison_from(4.0, 1.0, Some(2));
            if id % 2 == 1 {
                mob.health.current = 0.0;
            }
            mobs.push(mob);
        }
        let expected: Vec<_> = mobs
            .iter()
            .filter(|mob| mob.health.is_alive())
            .map(|mob| format!("{mob:?}"))
            .collect();
        let mut visited = Vec::new();
        mobs.retain(|mob| {
            visited.push(mob.id);
            mob.health.is_alive()
        });
        assert_eq!(visited, [1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(mobs.visible().ids(), &[2, 4, 6]);
        assert_eq!(
            mobs.iter()
                .map(|mob| format!("{mob:?}"))
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(mobs.resolve(1, 2), Some(0));
        assert_eq!(mobs.resolve(2, 3), None);

        let mob = mobs.row_mut(1);
        mob.status
            .tick_damage(mob.health, mob.resistances, mob.last_hit_boss_id, 0.05);
        assert_eq!(*mob.last_hit_boss_id, Some(2));
        assert!(mob.status.burned_this_tick);

        let capacity = mobs.capacity_bytes();
        mobs.retain(|_| false);
        assert!(mobs.is_empty());
        assert_eq!(mobs.capacity_bytes(), capacity);
        mobs.push(MobEntity::new_test(8, Vec2::ZERO, 1));
        let mob = mobs.row(0);
        assert_eq!(mob.id, 8);
        assert_eq!(mob.owner_hero_id, None);
        assert_eq!(mob.last_hit_boss_id, None);
        assert_eq!(mob.hero_skill_timers, [0.0; 4]);
    }
}

impl Extend<MobEntity> for MobTable {
    fn extend<T: IntoIterator<Item = MobEntity>>(&mut self, mobs: T) {
        let mobs = mobs.into_iter();
        self.reserve(mobs.size_hint().0);
        for mob in mobs {
            self.push(mob);
        }
    }
}

impl FromIterator<MobEntity> for MobTable {
    fn from_iter<T: IntoIterator<Item = MobEntity>>(mobs: T) -> Self {
        let mut table = Self::default();
        table.extend(mobs);
        table
    }
}

/// The columns borrowed for the independent motion update of one slot.
pub(super) struct MotionRow<'a> {
    pub tier: u8,
    pub echo: bool,
    pub pos: &'a mut Vec2,
    pub vel: &'a mut Vec2,
    pub health: &'a mut Health,
    pub status: &'a mut StatusEffects,
    pub last_hit_boss_id: &'a mut Option<u8>,
    pub knockback_vel: &'a mut Vec2,
    pub attack_timer: &'a mut f32,
    pub speed: f32,
    pub radius: f32,
    pub resistances: &'a Resistances,
    pub knockback_immune: bool,
    pub target_boss_id: Option<u8>,
}

impl MobTable {
    pub(super) fn for_each_motion(
        &mut self,
        parallel: bool,
        update: impl Fn(usize, MotionRow<'_>) + Sync,
    ) {
        let tiers = &self.visible.tier;
        let heroes = &self.visible.is_hero;
        let owners = &self.simulation.owner_hero_id;
        let row = |slot: usize,
                   (
            pos,
            vel,
            health,
            status,
            last_hit_boss_id,
            knockback_vel,
            attack_timer,
            &speed,
            &radius,
            resistances,
            &knockback_immune,
            &target_boss_id,
        ): (
            &mut Vec2,
            &mut Vec2,
            &mut Health,
            &mut StatusEffects,
            &mut Option<u8>,
            &mut Vec2,
            &mut f32,
            &f32,
            &f32,
            &Resistances,
            &bool,
            &Option<u8>,
        )| {
            update(
                slot,
                MotionRow {
                    tier: tiers[slot],
                    echo: tiers[slot] == 17 && !heroes[slot] && owners[slot].is_some(),
                    pos,
                    vel,
                    health,
                    status,
                    last_hit_boss_id,
                    knockback_vel,
                    attack_timer,
                    speed,
                    radius,
                    resistances,
                    knockback_immune,
                    target_boss_id,
                },
            );
        };
        if parallel {
            (
                &mut self.visible.pos[..],
                &mut self.visible.vel[..],
                &mut self.visible.health[..],
                &mut self.visible.status[..],
                &mut self.simulation.last_hit_boss_id[..],
                &mut self.simulation.knockback_vel[..],
                &mut self.simulation.attack_timer[..],
                &self.simulation.speed[..],
                &self.visible.radius[..],
                &self.simulation.resistances[..],
                &self.simulation.knockback_immune[..],
                &self.visible.target_boss_id[..],
            )
                .into_par_iter()
                .enumerate()
                .for_each(|(slot, columns)| row(slot, columns));
        } else {
            for slot in 0..self.len() {
                row(
                    slot,
                    (
                        &mut self.visible.pos[slot],
                        &mut self.visible.vel[slot],
                        &mut self.visible.health[slot],
                        &mut self.visible.status[slot],
                        &mut self.simulation.last_hit_boss_id[slot],
                        &mut self.simulation.knockback_vel[slot],
                        &mut self.simulation.attack_timer[slot],
                        &self.simulation.speed[slot],
                        &self.visible.radius[slot],
                        &self.simulation.resistances[slot],
                        &self.simulation.knockback_immune[slot],
                        &self.visible.target_boss_id[slot],
                    ),
                );
            }
        }
    }
}
