use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DamageType {
    Physical,
    Fire,
    Ice,
    Poison,
    Holy,
    True,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Faction {
    Boss,
    Director,
    Neutral,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

impl Health {
    pub fn new(max: f32) -> Self {
        Self { current: max, max }
    }

    pub fn is_alive(&self) -> bool {
        self.current > 0.0
    }

    /// Applies a hit and returns the HP actually removed, excluding overkill.
    #[inline]
    pub fn take_damage(&mut self, amount: f32) -> f32 {
        if !self.is_alive() || !amount.is_finite() || amount <= 0.0 {
            return 0.0;
        }
        let before = self.current;
        self.current = (before - amount).max(0.0);
        before - self.current
    }

    /// Records ownership only when the hit removes health from a living target.
    pub fn take_attributed_damage(
        &mut self,
        amount: f32,
        last_hit_boss_id: &mut Option<u8>,
        owner_boss_id: Option<u8>,
    ) -> f32 {
        let applied = self.take_damage(amount);
        if applied > 0.0 && owner_boss_id.is_some() {
            *last_hit_boss_id = owner_boss_id;
        }
        applied
    }

    pub fn heal(&mut self, amount: f32) {
        self.current = (self.current + amount).min(self.max);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Resistances {
    pub flat_armor: f32,
    pub physical_res: f32, // 0.0 .. 0.95
    pub fire_res: f32,
    pub ice_res: f32,
    pub poison_res: f32,
    pub holy_res: f32,
}

impl Default for Resistances {
    fn default() -> Self {
        Self {
            flat_armor: 0.0,
            physical_res: 0.0,
            fire_res: 0.0,
            ice_res: 0.0,
            poison_res: 0.0,
            holy_res: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageTarget {
    Boss,
    /// A queued hit captures the mob's current packed index and stable ID.
    /// Appending mobs preserves the index. Damage drains before compaction, so
    /// this index belongs only to the current tick. Resolution verifies the ID
    /// and uses it as a defensive fallback if the index no longer matches.
    Mob { index: usize, id: usize },
    Structure { id: usize },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DamagePacket {
    pub source_id: Option<usize>,
    pub owner_boss_id: Option<u8>,
    pub target: DamageTarget,
    pub amount: f32,
    pub damage_type: DamageType,
    pub armor_penetration: f32, // e.g. 0.20 = 20%
}

impl DamagePacket {
    #[inline]
    pub fn boss(
        source_id: Option<usize>,
        amount: f32,
        damage_type: DamageType,
        armor_penetration: f32,
    ) -> Self {
        Self {
            source_id,
            owner_boss_id: None,
            target: DamageTarget::Boss,
            amount,
            damage_type,
            armor_penetration,
        }
    }

    /// Creates a tick-local packet from a mob and its index in the current slice.
    #[inline]
    pub fn mob(
        source_id: Option<usize>,
        index: usize,
        id: usize,
        amount: f32,
        damage_type: DamageType,
        armor_penetration: f32,
    ) -> Self {
        Self {
            source_id,
            owner_boss_id: None,
            target: DamageTarget::Mob { index, id },
            amount,
            damage_type,
            armor_penetration,
        }
    }

    #[inline]
    pub fn structure(
        source_id: Option<usize>,
        id: usize,
        amount: f32,
        damage_type: DamageType,
        armor_penetration: f32,
    ) -> Self {
        Self {
            source_id,
            owner_boss_id: None,
            target: DamageTarget::Structure { id },
            amount,
            damage_type,
            armor_penetration,
        }
    }

    #[inline]
    pub fn with_owner(mut self, owner_boss_id: Option<u8>) -> Self {
        self.owner_boss_id = owner_boss_id;
        self
    }
}

impl Resistances {
    fn resistance(&self, damage: DamageType) -> f32 {
        match damage {
            DamageType::Physical => self.physical_res,
            DamageType::Fire => self.fire_res,
            DamageType::Ice => self.ice_res,
            DamageType::Poison => self.poison_res,
            DamageType::Holy => self.holy_res,
            DamageType::True => 0.0,
        }
    }

    pub fn is_immune_to(&self, damage: DamageType) -> bool {
        self.resistance(damage) >= 1.0
    }

    /// Возвращает процент снижения входящего физ. урона от брони по канонической гиперболической формуле (EHP scaling):
    /// Резист = (0.06 * Б) / (1 + 0.06 * |Б|)
    pub fn physical_reduction_from_armor(&self) -> f32 {
        (0.06 * self.flat_armor) / (1.0 + 0.06 * self.flat_armor.abs())
    }

    /// Applies resistance, then diminishing-return armor for physical damage.
    /// Armor uses 1 - (0.06 * B) / (1 + 0.06 * |B|), granting a constant +6% EHP per armor point
    /// and smoothly increasing damage on negative armor without singularities.
    pub fn calculate_damage(&self, packet: &DamagePacket, is_undead: bool) -> f32 {
        if packet.damage_type == DamageType::True {
            return packet.amount;
        }

        let mut incoming_amount = packet.amount;
        // Святой урон наносит +75% бонусного урона нежити
        if packet.damage_type == DamageType::Holy && is_undead {
            incoming_amount *= 1.75;
        }

        let base_res = self.resistance(packet.damage_type);
        if base_res >= 1.0 {
            // Immunity is a separate rule from penetrable resistance.
            return 0.0;
        }

        let penetration = packet.armor_penetration.clamp(0.0, 1.0);
        // Elemental and physical resistance vulnerabilities survive penetration.
        let effective_res = if base_res > 0.0 {
            base_res * (1.0 - penetration)
        } else {
            base_res
        }
        .clamp(-0.75, 0.95);
        let dmg_after_res = incoming_amount * (1.0 - effective_res);

        if packet.damage_type == DamageType::Physical {
            // Flat armor is scaled toward zero for both signs, as before.
            let effective_armor = self.flat_armor * (1.0 - penetration);
            let armor_multiplier = 1.0 - (0.06 * effective_armor) / (1.0 + 0.06 * effective_armor.abs());
            (dmg_after_res * armor_multiplier.max(0.0)).max(0.0)
        } else {
            // Elemental damage ignores flat armor but uses its resistance/vulnerability.
            dmg_after_res.max(0.0)
        }
    }
}

/// Статусные эффекты на сущностях (горение, замедление, заморозка, яд)
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StatusEffects {
    pub burn_timer: f32,
    pub burn_dps: f32,
    #[serde(skip)]
    burn_boss_id: Option<u8>,
    #[serde(skip)]
    pub burned_this_tick: bool,

    pub slow_timer: f32,
    pub slow_factor: f32,

    pub poison_timer: f32,
    pub poison_dps: f32,
    #[serde(skip)]
    poison_boss_id: Option<u8>,

    pub freeze_timer: f32,
}

impl StatusEffects {
    #[cfg(feature = "state-observer")]
    pub(crate) fn observer_owners(&self) -> (Option<u8>, Option<u8>) { (self.burn_boss_id, self.poison_boss_id) }

    pub fn is_slowed(&self) -> bool {
        self.slow_timer > 0.0
    }

    pub fn is_frozen(&self) -> bool {
        self.freeze_timer > 0.0
    }

    pub fn get_speed_multiplier(&self) -> f32 {
        if self.freeze_timer > 0.0 {
            0.0
        } else if self.slow_timer > 0.0 {
            (1.0 - self.slow_factor).clamp(0.2, 1.0)
        } else {
            1.0
        }
    }

    pub fn apply_burn(&mut self, duration: f32, dps: f32) {
        self.apply_burn_from(duration, dps, None);
    }

    pub fn apply_burn_from(&mut self, duration: f32, dps: f32, owner_boss_id: Option<u8>) {
        if self.burn_timer <= 0.0 || dps > self.burn_dps {
            self.burn_dps = dps;
            self.burn_boss_id = owner_boss_id;
        }
        self.burn_timer = self.burn_timer.max(duration);
    }

    pub fn apply_slow(&mut self, duration: f32, factor: f32) {
        self.slow_timer = self.slow_timer.max(duration);
        self.slow_factor = self.slow_factor.max(factor);
    }

    pub fn apply_poison(&mut self, duration: f32, dps: f32) {
        self.apply_poison_from(duration, dps, None);
    }

    pub fn apply_poison_from(&mut self, duration: f32, dps: f32, owner_boss_id: Option<u8>) {
        if self.poison_timer <= 0.0 || dps > self.poison_dps {
            self.poison_dps = dps;
            self.poison_boss_id = owner_boss_id;
        }
        self.poison_timer = self.poison_timer.max(duration);
    }

    pub fn tick_damage(&mut self, health: &mut Health, resistances: &Resistances, last_hit_boss_id: &mut Option<u8>, dt: f32) {
        let fire_immune = resistances.is_immune_to(DamageType::Fire);
        self.burned_this_tick = self.burn_timer > 0.0 && !fire_immune;
        for (timer, dps, owner, immune) in [
            (&mut self.burn_timer, &mut self.burn_dps, &mut self.burn_boss_id, fire_immune),
            (&mut self.poison_timer, &mut self.poison_dps, &mut self.poison_boss_id, resistances.is_immune_to(DamageType::Poison)),
        ] {
            if *timer > 0.0 {
                if !immune {
                    health.take_attributed_damage(*dps * dt, last_hit_boss_id, *owner);
                }
                *timer -= dt;
                if *timer <= 1e-4 {
                    *timer = 0.0;
                    *dps = 0.0;
                    *owner = None;
                }
            }
        }
    }

    pub fn apply_freeze(&mut self, duration: f32) {
        self.freeze_timer = self.freeze_timer.max(duration);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armor_penetration_contract_for_positive_and_negative_defenses() {
        let packet = |kind, penetration| DamagePacket::boss(None, 100.0, kind, penetration);
        let armored = Resistances {
            flat_armor: 10.0, physical_res: 0.25, fire_res: 0.4, ..Default::default()
        };
        let vulnerable = Resistances {
            flat_armor: -10.0, physical_res: -0.25, fire_res: -0.4, ..Default::default()
        };
        for (defense, kind, penetration, expected) in [
            (&armored, DamageType::Physical, 0.0, 46.875),
            (&armored, DamageType::Physical, 0.5, 87.5 / 1.3),
            (&armored, DamageType::Physical, 1.0, 100.0),
            (&armored, DamageType::Fire, 0.0, 60.0),
            (&armored, DamageType::Fire, 1.0, 100.0),
            (&vulnerable, DamageType::Physical, 0.0, 171.875),
            (&vulnerable, DamageType::Physical, 1.0, 125.0),
            (&vulnerable, DamageType::Fire, 0.0, 140.0),
            (&vulnerable, DamageType::Fire, 1.0, 140.0),
        ] {
            let applied = defense.calculate_damage(&packet(kind, penetration), false);
            assert!((applied - expected).abs() < 1e-4, "{kind:?}, {penetration}: {applied} vs {expected}");
        }
        assert_eq!(armored.calculate_damage(&packet(DamageType::Physical, -0.2), false), 46.875);
        assert_eq!(armored.calculate_damage(&packet(DamageType::Physical, 1.2), false), 100.0);
        assert_eq!(armored.calculate_damage(&packet(DamageType::Holy, 0.0), true), 175.0);
    }

    #[test]
    fn immunity_blocks_matching_typed_damage_even_at_full_penetration() {
        let defense = Resistances { fire_res: 1.0, poison_res: 0.99, ..Default::default() };
        let damage = |kind, penetration| defense.calculate_damage(&DamagePacket::boss(None, 100.0, kind, penetration), false);
        assert_eq!(damage(DamageType::Fire, 0.0), 0.0);
        assert_eq!(damage(DamageType::Fire, 0.03), 0.0);
        assert_eq!(damage(DamageType::Fire, 1.0), 0.0);
        assert_eq!(damage(DamageType::True, 0.0), 100.0);
        assert!((damage(DamageType::Poison, 0.0) - 5.0).abs() < 1e-4);
        assert_eq!(damage(DamageType::Poison, 1.0), 100.0);

        let mut status = StatusEffects::default();
        status.apply_burn_from(0.10, 120.0, Some(4));
        status.apply_poison_from(0.10, 20.0, Some(2));
        let mut health = Health::new(10.0);
        let mut owner = None;
        status.tick_damage(&mut health, &defense, &mut owner, 0.05);
        assert_eq!(owner, Some(2));
        assert_eq!(health.current, 9.0);
        assert!(!status.burned_this_tick);
    }

    #[test]
    fn health_never_counts_damage_past_zero_or_reassigns_a_dead_target() {
        let mut health = Health::new(7.0);
        let mut credit = None;
        assert_eq!(health.take_attributed_damage(100.0, &mut credit, Some(3)), 7.0);
        assert_eq!(health.take_attributed_damage(100.0, &mut credit, Some(4)), 0.0);
        assert_eq!(credit, Some(3));
        assert_eq!(health.current, 0.0);
        let mut health = Health::new(7.0);
        assert_eq!(health.take_damage(-1.0), 0.0);
        assert_eq!(health.take_damage(f32::NAN), 0.0);
        assert_eq!(health.current, 7.0);
    }

    #[test]
    fn status_kill_retains_attribution_when_later_effect_ticks() {
        let mut status = StatusEffects::default();
        status.apply_burn_from(0.05, 200.0, Some(2));
        status.apply_burn_from(0.05, 25.0, Some(3));
        status.apply_poison_from(0.05, 500.0, Some(4));
        let mut health = Health::new(5.0);
        let mut owner = Some(1);

        status.tick_damage(&mut health, &Resistances::default(), &mut owner, 0.05);

        assert_eq!(owner, Some(2));
        assert!(!health.is_alive());
        assert!(status.burned_this_tick);

        let mut health = Health::new(5.0);
        status.apply_burn_from(0.05, 20.0, Some(5));
        status.tick_damage(&mut health, &Resistances::default(), &mut owner, 0.05);

        assert_eq!(owner, Some(5));
        assert_eq!(health.current, 4.0);
    }
}
