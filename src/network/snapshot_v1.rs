//! Snapshot payload schema 1. Postcard encodes fields and enum variants in declaration order.
//! Changes to the layout or meaning require a new schema version.
use crate::protocol::commands::NetVec2;
use serde::{Deserialize, Serialize};

pub const VERSION: u16 = 1;
pub(super) const MAGIC: [u8; 4] = *b"AVSS";
pub(super) const MAX_LIGHTNING_ARCS: usize = 256;

#[cfg(test)]
#[path = "snapshot_v1_tests.rs"]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Frozen postcard tags, initially matching the existing weapon catalog indices.
pub enum WeaponId {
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
    BloodEmperorShroud,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Frozen postcard tags, initially matching the existing passive catalog indices.
pub enum PassiveId {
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
    MartyrVanguard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageType {
    Physical,
    Fire,
    Ice,
    Poison,
    Holy,
    True,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Faction {
    Boss,
    Director,
    Neutral,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PerkChoice {
    UpgradeWeapon(WeaponId),
    UpgradePassive(PassiveId),
    EvolveWeapon { from: WeaponId, to: WeaponId },
    LimitBreakDamage { weapon_idx: u8, name: String },
    LimitBreakCooldown { weapon_idx: u8, name: String },
    LimitBreakProjectiles { weapon_idx: u8, name: String },
    LimitBreakTitanVigor,
    LimitBreakAdaptiveArmor,
    LimitBreakPredatorSpeed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WeaponSlot {
    pub kind: WeaponId,
    pub level: u8,
    pub cooldown_timer: f32,
    pub base_cooldown: f32,
    pub damage: f32,
    pub is_evolved: bool,
    pub limit_break_level: u32,
    pub bonus_projectiles: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PassiveSlot {
    pub kind: PassiveId,
    pub level: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Inventory {
    pub weapons: Vec<WeaponSlot>,
    pub passives: Vec<PassiveSlot>,
    pub level: u32,
    pub current_xp: f32,
    pub xp_to_next_level: f32,
    pub last_chosen_perk: Option<String>,
    pub perk_announcement_timer: f32,
    pub astral_cloak_charges: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resistances {
    pub flat_armor: f32,
    pub physical_res: f32, // 0.0 .. 0.95
    pub fire_res: f32,
    pub ice_res: f32,
    pub poison_res: f32,
    pub holy_res: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusEffects {
    pub burn_timer: f32,
    pub burn_dps: f32,
    pub slow_timer: f32,
    pub slow_factor: f32,
    pub poison_timer: f32,
    pub poison_dps: f32,
    pub freeze_timer: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct World {
    pub sequence: u32,
    pub simulation_tick: u32,
    pub game_time: f32,
    pub match_duration_secs: f32,
    pub is_paused: bool,
    pub pause_initiator: Option<String>,
    pub bosses: Vec<Boss>,
    pub director: Option<Director>,
    pub mobs: Vec<Mob>,
    pub projectiles: Vec<Projectile>,
    pub gems: Vec<Gem>,
    pub structures: Vec<Structure>,
    pub acid_pools: Vec<Acid>,
    pub black_holes: Vec<BlackHole>,
    pub lightning_arcs: Vec<(NetVec2, NetVec2, f32)>,
    pub soul_link_tension: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Boss {
    pub id: u8,
    pub pos: NetVec2,
    pub vel: NetVec2,
    pub facing: NetVec2,
    pub name: String,
    pub skin: u8,
    pub health: Health,
    pub resistances: Resistances,
    pub inventory: Inventory,
    pub invulnerable_timer: f32,
    pub poison_timer: f32,
    pub poison_dps: f32,
    pub still_time: f32,
    pub mushroom_still_time: f32,
    pub revive_progress: f32,
    pub dash_cooldown: f32,
    pub blade_squall_angle: f32,
    pub light_bastion_angle: f32,
    pub pending_level_ups: u32,
    pub pending_relic_choices: u32,
    pub level_up_options: Option<Vec<PerkChoice>>,
    pub perk_offer_id: u64,
    pub death_ray: Option<(NetVec2, NetVec2, f32)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mob {
    pub id: u64,
    pub target_boss_id: Option<u8>,
    pub pos: NetVec2,
    pub vel: NetVec2,
    pub health: Health,
    pub status: StatusEffects,
    pub tier: u8,
    pub radius: f32,
    pub is_undead: bool,
    pub is_elite: bool,
    pub is_hero: bool,
    pub hero_enrage_timer: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Projectile {
    pub id: u64,
    pub pos: NetVec2,
    pub vel: NetVec2,
    pub damage: f32,
    pub damage_type: DamageType,
    pub radius: f32,
    pub faction: Faction,
    pub source_weapon: Option<WeaponId>,
    pub lifetime: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gem {
    pub id: u64,
    pub pos: NetVec2,
    pub xp_value: f32,
    pub is_magnet: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Structure {
    pub id: u64,
    pub pos: NetVec2,
    pub health: Health,
    pub resistances: Resistances,
    pub faction: Faction,
    pub radius: f32,
    pub structure_type: u8,
    pub pulse_timer: f32,
    pub spawn_timer: f32,
    pub lifetime: f32,
    pub max_lifetime: f32,
    pub is_active: bool,
    pub state_timer: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Acid {
    pub pos: NetVec2,
    pub radius: f32,
    pub lifetime: f32,
    pub dps: f32,
    pub corrosive: bool,
    pub is_director_source: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlackHole {
    pub id: u64,
    pub owner_id: u64,
    pub center_pos: NetVec2,
    pub radius: f32,
    pub orbit_angle: f32,
    pub orbit_dist: f32,
    pub orbit_speed: f32,
    pub duration: f32,
    pub is_active: bool,
    pub spin_angle: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Director {
    pub id: u8,
    pub points: f32,
    pub income_rate: f32,
    pub total_points_spent: f32,
    pub income_timer: f32,
    pub squad_cooldowns: [f32; 16],
    pub altar_cooldown: f32,
    pub altar_max_cooldown: f32,
    pub altar_tier_cooldowns: [f32; 15],
    pub wall_cooldown: f32,
    pub wall_max_cooldown: f32,
    pub time_since_last_spawn: f32,
    pub total_mobs_spawned: u64,
    pub mob_page: u8,
    pub grade_fury: u32,
    pub grade_carapace: u32,
    pub grade_pestilence: u32,
    pub hero_cooldown: f32,
    pub hero_max_cooldown: f32,
}
