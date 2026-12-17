//! Synchronous output from match rules. The receiver owns its visuals and audio.
use glam::Vec2;
use std::fmt;

/// Palette tokens carried by visual events. The window supplies their colors.
#[derive(Clone, Copy, Debug)]
pub enum Tint {
    LightGray,
    DarkGray,
    Yellow,
    Gold,
    Orange,
    Red,
    Maroon,
    Green,
    Lime,
    SkyBlue,
    Blue,
    Purple,
    Violet,
    DarkPurple,
    White,
    Blank,
    Magenta,
    AltarBuilt,
    AegisParry,
    MushroomHeal,
    CathedralAura,
    BansheeWail,
    AegisOrbiters,
    InvincibleBastion,
    AltarSpawn,
}

// This list is offline presentation data, not a packet, replay input or simulation state.
// Keep the original Velvet keys first for the debug tray and partial installs.
macro_rules! events {
    ($($key:ident),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum AudioEvent { $($key),+ }
        impl AudioEvent {
            pub const ALL: &'static [Self] = &[$(Self::$key),+];
        }
    }
}
events! {
    BossHit, BossDash, BossLevelUp, BossDeath, BladeSlash,
    FireBlast, LaserBeam, ArcaneScepter, LightningStrike, IceFreeze,
    RocketSwarm, SummonMob, AltarBuild, UpgradeGrade, UiClick,
    BookOpen, BookClose, ObeliskActivate, WindBlade, BladeSquall,
    FireAura, NetherBlaze, CastArcaneScepter, DeathRay, HolyHammer,
    LightBastion, IceShards, BlizzardStorm, PoisonOrbs, ToxicPestilence,
    ExecutionerAxe, WhirlwindCleaver, CelestialBow, StarfallBarrage, ThunderOrb,
    ThunderstormWrath, BloodDaggers, BloodHarvest, SingularityOrb, EventHorizon,
    ChainFrost, AbsoluteZero, BrimstoneRay, InfernalCataclysm, MissileSwarm,
    DoomsdayBarrage, ChainLightning, StormGodWrath, DivineBell, CathedralAura,
    SoulPhantoms, BansheeWail, AegisOrbiters, InvincibleBastion, FallingLuminary,
    ArmageddonStorm, VoidRift, SingularityCollapse, SacredScriptures, InfernalLiturgy,
    FaithBoomerang, HeavenlyJudgment, CursedChalice, BloodDeluge, VampiricAura,
    SoulFeast, RunicPrism, SpatialShatter, AbyssalBeam, ApocalypseCascade,
    ChronoStasis, InfiniteDilation, AstralCloak, BloodEmperorShroud, Meditation,
    MeditationEnd, LinkContact, ReviveStart, ReviveBreak, ReviveDone,
    Barrier, Parry, ChainJump, Mortar, Ember,
    HarvestSoul, Phylactery, Spores, Evolve, Wall,
    Fury, Carapace, Plague, AltarWave, AltarMend,
    AltarBreak, RiftBreach, RiftClose, Volley03, Volley07,
    Volley08, Volley11, Volley15, Volley16, Kamikaze05,
    HoleWarn, HoleLive, Twins, Absorb, Nova,
    Echo, Magma, Cage, BurningShell, Meteor,
    HeroRage, Call01, Call02, Call03, Call04,
    Call05, Call06, Call07, Call08, Call09,
    Call10, Call11, Call12, Call13, Call14,
    Call15, Call16, Call17, Call18, Build01,
    Build02, Build03, Build04, Build05, Build06,
    Build07, Build08, Build09, Build10, Build11,
    Build12, Build13, Build14, Build15, Build16,
}
impl AudioEvent {
    pub(crate) fn weapon(kind: crate::ecs::components::inventory::WeaponType) -> Self {
        use crate::ecs::components::inventory::WeaponType as W;
        match kind {
            W::WindBlade => Self::WindBlade,
            W::BladeSquall => Self::BladeSquall,
            W::FireAura => Self::FireAura,
            W::NetherBlaze => Self::NetherBlaze,
            W::ArcaneScepter => Self::CastArcaneScepter,
            W::DeathRay => Self::DeathRay,
            W::HolyHammer => Self::HolyHammer,
            W::LightBastion => Self::LightBastion,
            W::IceShards => Self::IceShards,
            W::BlizzardStorm => Self::BlizzardStorm,
            W::PoisonOrbs => Self::PoisonOrbs,
            W::ToxicPestilence => Self::ToxicPestilence,
            W::ExecutionerAxe => Self::ExecutionerAxe,
            W::WhirlwindCleaver => Self::WhirlwindCleaver,
            W::CelestialBow => Self::CelestialBow,
            W::StarfallBarrage => Self::StarfallBarrage,
            W::ThunderOrb => Self::ThunderOrb,
            W::ThunderstormWrath => Self::ThunderstormWrath,
            W::BloodDaggers => Self::BloodDaggers,
            W::BloodHarvest => Self::BloodHarvest,
            W::SingularityOrb => Self::SingularityOrb,
            W::EventHorizon => Self::EventHorizon,
            W::ChainFrost => Self::ChainFrost,
            W::AbsoluteZero => Self::AbsoluteZero,
            W::BrimstoneRay => Self::BrimstoneRay,
            W::InfernalCataclysm => Self::InfernalCataclysm,
            W::MissileSwarm => Self::MissileSwarm,
            W::DoomsdayBarrage => Self::DoomsdayBarrage,
            W::ChainLightning => Self::ChainLightning,
            W::StormGodWrath => Self::StormGodWrath,
            W::DivineBell => Self::DivineBell,
            W::CathedralAura => Self::CathedralAura,
            W::SoulPhantoms => Self::SoulPhantoms,
            W::BansheeWail => Self::BansheeWail,
            W::AegisOrbiters => Self::AegisOrbiters,
            W::InvincibleBastion => Self::InvincibleBastion,
            W::FallingLuminary => Self::FallingLuminary,
            W::ArmageddonStorm => Self::ArmageddonStorm,
            W::VoidRift => Self::VoidRift,
            W::SingularityCollapse => Self::SingularityCollapse,
            W::SacredScriptures => Self::SacredScriptures,
            W::InfernalLiturgy => Self::InfernalLiturgy,
            W::FaithBoomerang => Self::FaithBoomerang,
            W::HeavenlyJudgment => Self::HeavenlyJudgment,
            W::CursedChalice => Self::CursedChalice,
            W::BloodDeluge => Self::BloodDeluge,
            W::VampiricAura => Self::VampiricAura,
            W::SoulFeast => Self::SoulFeast,
            W::RunicPrism => Self::RunicPrism,
            W::SpatialShatter => Self::SpatialShatter,
            W::AbyssalBeam => Self::AbyssalBeam,
            W::ApocalypseCascade => Self::ApocalypseCascade,
            W::ChronoStasis => Self::ChronoStasis,
            W::InfiniteDilation => Self::InfiniteDilation,
            W::AstralCloak => Self::AstralCloak,
            W::BloodEmperorShroud => Self::BloodEmperorShroud,
        }
    }

    pub(crate) fn call(tier: u8) -> Self {
        match tier {
            1 => Self::Call01,
            2 => Self::Call02,
            3 => Self::Call03,
            4 => Self::Call04,
            5 => Self::Call05,
            6 => Self::Call06,
            7 => Self::Call07,
            8 => Self::Call08,
            9 => Self::Call09,
            10 => Self::Call10,
            11 => Self::Call11,
            12 => Self::Call12,
            13 => Self::Call13,
            14 => Self::Call14,
            15 => Self::Call15,
            16 => Self::Call16,
            17 => Self::Call17,
            18 => Self::Call18,
            _ => Self::SummonMob,
        }
    }

    pub(crate) fn build(tier: u8) -> Self {
        match tier {
            1 => Self::Build01,
            2 => Self::Build02,
            3 => Self::Build03,
            4 => Self::Build04,
            5 => Self::Build05,
            6 => Self::Build06,
            7 => Self::Build07,
            8 => Self::Build08,
            9 => Self::Build09,
            10 => Self::Build10,
            11 => Self::Build11,
            12 => Self::Build12,
            13 => Self::Build13,
            14 => Self::Build14,
            15 => Self::Build15,
            16 => Self::Build16,
            _ => Self::AltarBuild,
        }
    }

    pub(crate) fn grade(index: u8) -> Self {
        match index {
            0 => Self::Fury,
            1 => Self::Carapace,
            2 => Self::Plague,
            _ => Self::UpgradeGrade,
        }
    }
}

/// Inputs for effects that sample the client's visual RNG.
pub enum Cue {
    Dash { from: Vec2, to: Vec2 },
    MeditationSpark { pos: Vec2 },
    MushroomSpores { pos: Vec2, radius: f32 },
    Miasma { pos: Vec2 },
    SoulLinkSpark { pos: Vec2, toward: Vec2 },
    HitSpark { pos: Vec2, tint: Tint },
}

#[derive(Clone, Copy)]
pub enum DamageNotice {
    BossProjectile,
    BossExplosion,
    StructureQueued,
    StructureProjectile,
    Critical,
}

pub enum PresentationEvent<'a> {
    Damage {
        pos: Vec2,
        amount: f32,
        kind: DamageNotice,
    },
    Text {
        pos: Vec2,
        text: fmt::Arguments<'a>,
        tint: Tint,
        scale: f32,
    },
    Burst {
        pos: Vec2,
        count: usize,
        tint: Tint,
        speed: f32,
    },
    Audio(AudioEvent),
    Shake(f32),
    Age(f32),
    Cue(Cue),
}

pub trait PresentationSink {
    fn enabled(&self) -> bool;
    /// Authoritative cleanup only. No event is synthesized from a culled or
    /// missing replica; no traffic or state is added to World or the wire.
    fn mob_defeated(&mut self, _pos: Vec2, _radius: f32, _id: usize) {}
    fn emit(&mut self, event: PresentationEvent<'_>);
}

impl dyn PresentationSink + '_ {
    pub(crate) fn damage(&mut self, pos: Vec2, amount: f32, kind: DamageNotice) {
        if self.enabled() {
            self.emit(PresentationEvent::Damage { pos, amount, kind });
        }
    }

    pub(crate) fn add_floating_text(
        &mut self,
        pos: Vec2,
        text: fmt::Arguments<'_>,
        tint: Tint,
        scale: f32,
    ) {
        if self.enabled() {
            self.emit(PresentationEvent::Text {
                pos,
                text,
                tint,
                scale,
            });
        }
    }

    pub(crate) fn spawn_particles(&mut self, pos: Vec2, count: usize, tint: Tint, speed: f32) {
        if self.enabled() {
            self.emit(PresentationEvent::Burst {
                pos,
                count,
                tint,
                speed,
            });
        }
    }

    pub(crate) fn push_audio(&mut self, event: AudioEvent) {
        if self.enabled() {
            self.emit(PresentationEvent::Audio(event));
        }
    }

    pub(crate) fn shake_screen(&mut self, amount: f32) {
        if self.enabled() {
            self.emit(PresentationEvent::Shake(amount));
        }
    }

    pub(crate) fn cue(&mut self, cue: Cue) {
        if self.enabled() {
            self.emit(PresentationEvent::Cue(cue));
        }
    }
}

pub struct NoPresentation;

impl PresentationSink for NoPresentation {
    fn enabled(&self) -> bool {
        false
    }
    fn emit(&mut self, _: PresentationEvent<'_>) {}
}
#[cfg(test)]
#[path = "atelier_tests.rs"]
mod atelier_tests;
