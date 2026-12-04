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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioEvent {
    BossHit,
    BossDash,
    BossLevelUp,
    BossDeath,
    BladeSlash,
    FireBlast,
    LaserBeam,
    ArcaneScepter,
    LightningStrike,
    IceFreeze,
    RocketSwarm,
    SummonMob,
    AltarBuild,
    UpgradeGrade,
    UiClick,
    BookOpen,
    BookClose,
    ObeliskActivate,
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
