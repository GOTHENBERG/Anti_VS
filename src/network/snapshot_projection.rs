//! Converts between the versioned wire types and runtime presentation state.
use super::snapshot_v1 as wire;
use crate::ecs::components::{combat, inventory};
use crate::ecs::world::{
    AcidPoolEntity, BlackHoleEntity, DirectorState, MobEntity, ProjectileEntity, SoulGemEntity,
    StructureEntity,
};
use macroquad::prelude::Vec2;

macro_rules! map_enum {
    ($runtime:path, $wire:path; $($variant:ident),+ $(,)?) => {
        impl From<$runtime> for $wire {
            fn from(value: $runtime) -> Self {
                use $runtime as Runtime;
                match value { $(Runtime::$variant => Self::$variant),+ }
            }
        }

        impl From<$wire> for $runtime {
            fn from(value: $wire) -> Self {
                use $wire as Wire;
                match value { $(Wire::$variant => Self::$variant),+ }
            }
        }
    };
}

map_enum!(inventory::WeaponType, wire::WeaponId;
    WindBlade,
    FireAura,
    ArcaneScepter,
    HolyHammer,
    IceShards,
    PoisonOrbs,
    ExecutionerAxe,
    CelestialBow,
    ThunderOrb,
    BloodDaggers,
    SingularityOrb,
    ChainFrost,
    BrimstoneRay,
    MissileSwarm,
    ChainLightning,
    DivineBell,
    SoulPhantoms,
    AegisOrbiters,
    FallingLuminary,
    VoidRift,
    BladeSquall,
    NetherBlaze,
    DeathRay,
    LightBastion,
    BlizzardStorm,
    ToxicPestilence,
    WhirlwindCleaver,
    StarfallBarrage,
    ThunderstormWrath,
    BloodHarvest,
    EventHorizon,
    AbsoluteZero,
    InfernalCataclysm,
    DoomsdayBarrage,
    StormGodWrath,
    CathedralAura,
    BansheeWail,
    InvincibleBastion,
    ArmageddonStorm,
    SingularityCollapse,
    SacredScriptures,
    FaithBoomerang,
    CursedChalice,
    VampiricAura,
    RunicPrism,
    AbyssalBeam,
    ChronoStasis,
    AstralCloak,
    InfernalLiturgy,
    HeavenlyJudgment,
    BloodDeluge,
    SoulFeast,
    SpatialShatter,
    ApocalypseCascade,
    InfiniteDilation,
    BloodEmperorShroud,);

map_enum!(inventory::PassiveType, wire::PassiveId;
    SpeedGloves,
    GiantHeart,
    CooldownTome,
    LightArmor,
    FrostRing,
    CorrosiveFlask,
    CrimsonHeartstone,
    EagleScope,
    ChronoHourglass,
    MagnetSphere,
    TeslaCoil,
    FortuneCoin,
    PrismaticFocus,
    TitanAegis,
    RevivalPhylactery,
    ElderMageShard,
    DoomedBlade,
    OccultPrism,
    SolarRelic,
    StaticCore,
    ColossalEye,
    BlessedHeart,
    Pyromaniac,
    SoulHarvester,
    DivinityAura,
    UkuleleResonance,
    FateWeaver,
    CalamityMortar,
    SporeMushroom,
    TwinPrism,
    AbyssalBrazier,
    AbyssalCurseStone,
    MoonDew,
    GoldenSeal,
    TitanBloodArmor,
    FrenzyIchor,
    MartyrVanguard,);

map_enum!(combat::DamageType, wire::DamageType;
    Physical,
    Fire,
    Ice,
    Poison,
    Holy,
    True,);

map_enum!(combat::Faction, wire::Faction;
    Boss,
    Director,
    Neutral,);

impl From<&combat::Health> for wire::Health {
    fn from(value: &combat::Health) -> Self {
        Self {
            current: value.current,
            max: value.max,
        }
    }
}

impl From<wire::Health> for combat::Health {
    fn from(value: wire::Health) -> Self {
        Self {
            current: value.current,
            max: value.max,
        }
    }
}

impl From<&combat::Resistances> for wire::Resistances {
    fn from(value: &combat::Resistances) -> Self {
        Self {
            flat_armor: value.flat_armor,
            physical_res: value.physical_res,
            fire_res: value.fire_res,
            ice_res: value.ice_res,
            poison_res: value.poison_res,
            holy_res: value.holy_res,
        }
    }
}

impl From<wire::Resistances> for combat::Resistances {
    fn from(value: wire::Resistances) -> Self {
        Self {
            flat_armor: value.flat_armor,
            physical_res: value.physical_res,
            fire_res: value.fire_res,
            ice_res: value.ice_res,
            poison_res: value.poison_res,
            holy_res: value.holy_res,
        }
    }
}

impl From<&combat::StatusEffects> for wire::StatusEffects {
    fn from(value: &combat::StatusEffects) -> Self {
        Self {
            burn_timer: value.burn_timer,
            burn_dps: value.burn_dps,
            slow_timer: value.slow_timer,
            slow_factor: value.slow_factor,
            poison_timer: value.poison_timer,
            poison_dps: value.poison_dps,
            freeze_timer: value.freeze_timer,
        }
    }
}

impl From<wire::StatusEffects> for combat::StatusEffects {
    fn from(value: wire::StatusEffects) -> Self {
        let mut status = Self::default();
        status.burn_timer = value.burn_timer;
        status.burn_dps = value.burn_dps;
        status.slow_timer = value.slow_timer;
        status.slow_factor = value.slow_factor;
        status.poison_timer = value.poison_timer;
        status.poison_dps = value.poison_dps;
        status.freeze_timer = value.freeze_timer;
        status
    }
}

impl From<&DirectorState> for wire::Director {
    fn from(value: &DirectorState) -> Self {
        Self {
            id: value.id,
            points: value.points,
            income_rate: value.income_rate,
            total_points_spent: value.total_points_spent,
            income_timer: value.income_timer,
            squad_cooldowns: value.squad_cooldowns,
            altar_cooldown: value.altar_cooldown,
            altar_max_cooldown: value.altar_max_cooldown,
            altar_tier_cooldowns: value.altar_tier_cooldowns,
            wall_cooldown: value.wall_cooldown,
            wall_max_cooldown: value.wall_max_cooldown,
            time_since_last_spawn: value.time_since_last_spawn,
            total_mobs_spawned: value.total_mobs_spawned as u64,
            mob_page: value.mob_page,
            grade_fury: value.grade_fury,
            grade_carapace: value.grade_carapace,
            grade_pestilence: value.grade_pestilence,
            hero_cooldown: value.hero_cooldown,
            hero_max_cooldown: value.hero_max_cooldown,
        }
    }
}

impl From<wire::Director> for DirectorState {
    fn from(value: wire::Director) -> Self {
        Self {
            id: value.id,
            points: value.points,
            income_rate: value.income_rate,
            total_points_spent: value.total_points_spent,
            income_timer: value.income_timer,
            squad_cooldowns: value.squad_cooldowns,
            altar_cooldown: value.altar_cooldown,
            altar_max_cooldown: value.altar_max_cooldown,
            altar_tier_cooldowns: value.altar_tier_cooldowns,
            wall_cooldown: value.wall_cooldown,
            wall_max_cooldown: value.wall_max_cooldown,
            time_since_last_spawn: value.time_since_last_spawn,
            total_mobs_spawned: usize::try_from(value.total_mobs_spawned).unwrap_or(usize::MAX),
            mob_page: value.mob_page,
            grade_fury: value.grade_fury,
            grade_carapace: value.grade_carapace,
            grade_pestilence: value.grade_pestilence,
            hero_cooldown: value.hero_cooldown,
            hero_max_cooldown: value.hero_max_cooldown,
        }
    }
}

impl From<&inventory::WeaponSlot> for wire::WeaponSlot {
    fn from(value: &inventory::WeaponSlot) -> Self {
        Self {
            kind: value.kind.into(),
            level: value.level,
            cooldown_timer: value.cooldown_timer,
            base_cooldown: value.base_cooldown,
            damage: value.damage,
            is_evolved: value.is_evolved,
            limit_break_level: value.limit_break_level,
            bonus_projectiles: value.bonus_projectiles,
        }
    }
}

impl From<wire::WeaponSlot> for inventory::WeaponSlot {
    fn from(value: wire::WeaponSlot) -> Self {
        Self {
            kind: value.kind.into(),
            level: value.level,
            cooldown_timer: value.cooldown_timer,
            base_cooldown: value.base_cooldown,
            damage: value.damage,
            is_evolved: value.is_evolved,
            limit_break_level: value.limit_break_level,
            bonus_projectiles: value.bonus_projectiles,
        }
    }
}

impl From<&inventory::PassiveSlot> for wire::PassiveSlot {
    fn from(value: &inventory::PassiveSlot) -> Self {
        Self {
            kind: value.kind.into(),
            level: value.level,
        }
    }
}

impl From<wire::PassiveSlot> for inventory::PassiveSlot {
    fn from(value: wire::PassiveSlot) -> Self {
        Self {
            kind: value.kind.into(),
            level: value.level,
        }
    }
}

impl From<&inventory::BossInventory> for wire::Inventory {
    fn from(value: &inventory::BossInventory) -> Self {
        Self {
            weapons: value.weapons.iter().map(wire::WeaponSlot::from).collect(),
            passives: value.passives.iter().map(wire::PassiveSlot::from).collect(),
            level: value.level,
            current_xp: value.current_xp,
            xp_to_next_level: value.xp_to_next_level,
            last_chosen_perk: value.last_chosen_perk.clone(),
            perk_announcement_timer: value.perk_announcement_timer,
            astral_cloak_charges: value.astral_cloak_charges,
        }
    }
}

impl From<wire::Inventory> for inventory::BossInventory {
    fn from(value: wire::Inventory) -> Self {
        Self {
            passives: value
                .passives
                .into_iter()
                .map(inventory::PassiveSlot::from)
                .collect(),
            level: value.level,
            current_xp: value.current_xp,
            xp_to_next_level: value.xp_to_next_level,
            last_chosen_perk: value.last_chosen_perk,
            perk_announcement_timer: value.perk_announcement_timer,
            astral_cloak_charges: value.astral_cloak_charges,
            ..Self::with_weapons(
                value
                    .weapons
                    .into_iter()
                    .map(inventory::WeaponSlot::from)
                    .collect(),
            )
        }
    }
}

impl From<&inventory::PerkChoice> for wire::PerkChoice {
    fn from(value: &inventory::PerkChoice) -> Self {
        use inventory::PerkChoice as Source;
        match value {
            Source::UpgradeWeapon(kind) => Self::UpgradeWeapon((*kind).into()),
            Source::UpgradePassive(kind) => Self::UpgradePassive((*kind).into()),
            Source::EvolveWeapon { from, to } => Self::EvolveWeapon {
                from: (*from).into(),
                to: (*to).into(),
            },
            Source::LimitBreakDamage { weapon_idx, name } => Self::LimitBreakDamage {
                weapon_idx: u8::try_from(*weapon_idx).unwrap_or(u8::MAX),
                name: name.clone(),
            },
            Source::LimitBreakCooldown { weapon_idx, name } => Self::LimitBreakCooldown {
                weapon_idx: u8::try_from(*weapon_idx).unwrap_or(u8::MAX),
                name: name.clone(),
            },
            Source::LimitBreakProjectiles { weapon_idx, name } => Self::LimitBreakProjectiles {
                weapon_idx: u8::try_from(*weapon_idx).unwrap_or(u8::MAX),
                name: name.clone(),
            },
            Source::LimitBreakTitanVigor => Self::LimitBreakTitanVigor,
            Source::LimitBreakAdaptiveArmor => Self::LimitBreakAdaptiveArmor,
            Source::LimitBreakPredatorSpeed => Self::LimitBreakPredatorSpeed,
        }
    }
}

impl From<wire::PerkChoice> for inventory::PerkChoice {
    fn from(value: wire::PerkChoice) -> Self {
        use wire::PerkChoice as Source;
        match value {
            Source::UpgradeWeapon(kind) => Self::UpgradeWeapon(kind.into()),
            Source::UpgradePassive(kind) => Self::UpgradePassive(kind.into()),
            Source::EvolveWeapon { from, to } => Self::EvolveWeapon {
                from: from.into(),
                to: to.into(),
            },
            Source::LimitBreakDamage { weapon_idx, name } => Self::LimitBreakDamage {
                weapon_idx: usize::from(weapon_idx),
                name,
            },
            Source::LimitBreakCooldown { weapon_idx, name } => Self::LimitBreakCooldown {
                weapon_idx: usize::from(weapon_idx),
                name,
            },
            Source::LimitBreakProjectiles { weapon_idx, name } => Self::LimitBreakProjectiles {
                weapon_idx: usize::from(weapon_idx),
                name,
            },
            Source::LimitBreakTitanVigor => Self::LimitBreakTitanVigor,
            Source::LimitBreakAdaptiveArmor => Self::LimitBreakAdaptiveArmor,
            Source::LimitBreakPredatorSpeed => Self::LimitBreakPredatorSpeed,
        }
    }
}

impl From<wire::Mob> for MobEntity {
    fn from(mob: wire::Mob) -> Self {
        Self {
            id: mob.id as usize,
            target_boss_id: mob.target_boss_id,
            pos: mob.pos.into(),
            vel: mob.vel.into(),
            speed: 0.0,
            health: mob.health.into(),
            resistances: combat::Resistances::default(),
            status: mob.status.into(),
            damage: 0.0,
            tier: mob.tier,
            radius: mob.radius,
            is_undead: mob.is_undead,
            is_elite: mob.is_elite,
            knockback_immune: false,
            knockback_vel: Vec2::ZERO,
            attack_timer: 0.0,
            is_hero: mob.is_hero,
            hero_enrage_timer: mob.hero_enrage_timer,
            hero_skill_timers: [0.0; 4],
            attack_count: 0,
            has_duplicated: false,
            owner_hero_id: None,
            last_hit_boss_id: None,
        }
    }
}

impl From<wire::Projectile> for ProjectileEntity {
    fn from(projectile: wire::Projectile) -> Self {
        Self {
            id: projectile.id as usize,
            pos: projectile.pos.into(),
            prev_pos: projectile.pos.into(),
            vel: projectile.vel.into(),
            damage: projectile.damage,
            damage_type: projectile.damage_type.into(),
            armor_penetration: 0.0,
            lifetime: projectile.lifetime,
            radius: projectile.radius,
            pierce: 0,
            faction: projectile.faction.into(),
            owner_boss_id: None,
            source_weapon: projectile.source_weapon.map(Into::into),
            homing_strength: 0.0,
        }
    }
}

impl From<wire::Gem> for SoulGemEntity {
    fn from(gem: wire::Gem) -> Self {
        Self {
            id: gem.id as usize,
            pos: gem.pos.into(),
            xp_value: gem.xp_value,
            is_magnet: gem.is_magnet,
        }
    }
}

impl From<wire::Structure> for StructureEntity {
    fn from(structure: wire::Structure) -> Self {
        Self {
            id: structure.id as usize,
            pos: structure.pos.into(),
            health: structure.health.into(),
            resistances: structure.resistances.into(),
            faction: structure.faction.into(),
            radius: structure.radius,
            structure_type: structure.structure_type,
            pulse_timer: structure.pulse_timer,
            spawn_timer: structure.spawn_timer,
            lifetime: structure.lifetime,
            max_lifetime: structure.max_lifetime,
            is_active: structure.is_active,
            state_timer: structure.state_timer,
        }
    }
}

impl From<wire::Acid> for AcidPoolEntity {
    fn from(pool: wire::Acid) -> Self {
        Self {
            pos: pool.pos.into(),
            radius: pool.radius,
            lifetime: pool.lifetime,
            dps: pool.dps,
            corrosive: pool.corrosive,
            is_director_source: pool.is_director_source,
            owner_boss_id: None,
        }
    }
}

impl From<wire::BlackHole> for BlackHoleEntity {
    fn from(bh: wire::BlackHole) -> Self {
        Self {
            id: bh.id as usize,
            owner_id: bh.owner_id as usize,
            center_pos: bh.center_pos.into(),
            radius: bh.radius,
            orbit_angle: bh.orbit_angle,
            orbit_dist: bh.orbit_dist,
            orbit_speed: bh.orbit_speed,
            duration: bh.duration,
            is_active: bh.is_active,
            spin_angle: bh.spin_angle,
        }
    }
}
