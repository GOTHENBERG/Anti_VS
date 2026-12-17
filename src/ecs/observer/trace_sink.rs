use super::{Atom, Fields};
use crate::presentation::{AudioEvent, Cue, DamageNotice, PresentationEvent, PresentationSink, Tint};
use glam::Vec2;
fn tint(v: Tint) -> &'static str {
    match v {
        Tint::LightGray => "LightGray",
        Tint::DarkGray => "DarkGray",
        Tint::Yellow => "Yellow",
        Tint::Gold => "Gold",
        Tint::Orange => "Orange",
        Tint::Red => "Red",
        Tint::Maroon => "Maroon",
        Tint::Green => "Green",
        Tint::Lime => "Lime",
        Tint::SkyBlue => "SkyBlue",
        Tint::Blue => "Blue",
        Tint::Purple => "Purple",
        Tint::Violet => "Violet",
        Tint::DarkPurple => "DarkPurple",
        Tint::White => "White",
        Tint::Blank => "Blank",
        Tint::Magenta => "Magenta",
        Tint::AltarBuilt => "AltarBuilt",
        Tint::AegisParry => "AegisParry",
        Tint::MushroomHeal => "MushroomHeal",
        Tint::CathedralAura => "CathedralAura",
        Tint::BansheeWail => "BansheeWail",
        Tint::AegisOrbiters => "AegisOrbiters",
        Tint::InvincibleBastion => "InvincibleBastion",
        Tint::AltarSpawn => "AltarSpawn",
    }
}
fn audioevent(v: AudioEvent) -> &'static str {
    match v {
        AudioEvent::BossHit => "BossHit",
        AudioEvent::BossDash => "BossDash",
        AudioEvent::BossLevelUp => "BossLevelUp",
        AudioEvent::BossDeath => "BossDeath",
        AudioEvent::BladeSlash => "BladeSlash",
        AudioEvent::FireBlast => "FireBlast",
        AudioEvent::LaserBeam => "LaserBeam",
        AudioEvent::ArcaneScepter => "ArcaneScepter",
        AudioEvent::LightningStrike => "LightningStrike",
        AudioEvent::IceFreeze => "IceFreeze",
        AudioEvent::RocketSwarm => "RocketSwarm",
        AudioEvent::SummonMob => "SummonMob",
        AudioEvent::AltarBuild => "AltarBuild",
        AudioEvent::UpgradeGrade => "UpgradeGrade",
        AudioEvent::UiClick => "UiClick",
        AudioEvent::BookOpen => "BookOpen",
        AudioEvent::BookClose => "BookClose",
        AudioEvent::ObeliskActivate => "ObeliskActivate",
        AudioEvent::WindBlade => "WindBlade",
        AudioEvent::BladeSquall => "BladeSquall",
        AudioEvent::FireAura => "FireAura",
        AudioEvent::NetherBlaze => "NetherBlaze",
        AudioEvent::CastArcaneScepter => "CastArcaneScepter",
        AudioEvent::DeathRay => "DeathRay",
        AudioEvent::HolyHammer => "HolyHammer",
        AudioEvent::LightBastion => "LightBastion",
        AudioEvent::IceShards => "IceShards",
        AudioEvent::BlizzardStorm => "BlizzardStorm",
        AudioEvent::PoisonOrbs => "PoisonOrbs",
        AudioEvent::ToxicPestilence => "ToxicPestilence",
        AudioEvent::ExecutionerAxe => "ExecutionerAxe",
        AudioEvent::WhirlwindCleaver => "WhirlwindCleaver",
        AudioEvent::CelestialBow => "CelestialBow",
        AudioEvent::StarfallBarrage => "StarfallBarrage",
        AudioEvent::ThunderOrb => "ThunderOrb",
        AudioEvent::ThunderstormWrath => "ThunderstormWrath",
        AudioEvent::BloodDaggers => "BloodDaggers",
        AudioEvent::BloodHarvest => "BloodHarvest",
        AudioEvent::SingularityOrb => "SingularityOrb",
        AudioEvent::EventHorizon => "EventHorizon",
        AudioEvent::ChainFrost => "ChainFrost",
        AudioEvent::AbsoluteZero => "AbsoluteZero",
        AudioEvent::BrimstoneRay => "BrimstoneRay",
        AudioEvent::InfernalCataclysm => "InfernalCataclysm",
        AudioEvent::MissileSwarm => "MissileSwarm",
        AudioEvent::DoomsdayBarrage => "DoomsdayBarrage",
        AudioEvent::ChainLightning => "ChainLightning",
        AudioEvent::StormGodWrath => "StormGodWrath",
        AudioEvent::DivineBell => "DivineBell",
        AudioEvent::CathedralAura => "CathedralAura",
        AudioEvent::SoulPhantoms => "SoulPhantoms",
        AudioEvent::BansheeWail => "BansheeWail",
        AudioEvent::AegisOrbiters => "AegisOrbiters",
        AudioEvent::InvincibleBastion => "InvincibleBastion",
        AudioEvent::FallingLuminary => "FallingLuminary",
        AudioEvent::ArmageddonStorm => "ArmageddonStorm",
        AudioEvent::VoidRift => "VoidRift",
        AudioEvent::SingularityCollapse => "SingularityCollapse",
        AudioEvent::SacredScriptures => "SacredScriptures",
        AudioEvent::InfernalLiturgy => "InfernalLiturgy",
        AudioEvent::FaithBoomerang => "FaithBoomerang",
        AudioEvent::HeavenlyJudgment => "HeavenlyJudgment",
        AudioEvent::CursedChalice => "CursedChalice",
        AudioEvent::BloodDeluge => "BloodDeluge",
        AudioEvent::VampiricAura => "VampiricAura",
        AudioEvent::SoulFeast => "SoulFeast",
        AudioEvent::RunicPrism => "RunicPrism",
        AudioEvent::SpatialShatter => "SpatialShatter",
        AudioEvent::AbyssalBeam => "AbyssalBeam",
        AudioEvent::ApocalypseCascade => "ApocalypseCascade",
        AudioEvent::ChronoStasis => "ChronoStasis",
        AudioEvent::InfiniteDilation => "InfiniteDilation",
        AudioEvent::AstralCloak => "AstralCloak",
        AudioEvent::BloodEmperorShroud => "BloodEmperorShroud",
        AudioEvent::Meditation => "Meditation",
        AudioEvent::MeditationEnd => "MeditationEnd",
        AudioEvent::LinkContact => "LinkContact",
        AudioEvent::ReviveStart => "ReviveStart",
        AudioEvent::ReviveBreak => "ReviveBreak",
        AudioEvent::ReviveDone => "ReviveDone",
        AudioEvent::Barrier => "Barrier",
        AudioEvent::Parry => "Parry",
        AudioEvent::ChainJump => "ChainJump",
        AudioEvent::Mortar => "Mortar",
        AudioEvent::Ember => "Ember",
        AudioEvent::HarvestSoul => "HarvestSoul",
        AudioEvent::Phylactery => "Phylactery",
        AudioEvent::Spores => "Spores",
        AudioEvent::Evolve => "Evolve",
        AudioEvent::Wall => "Wall",
        AudioEvent::Fury => "Fury",
        AudioEvent::Carapace => "Carapace",
        AudioEvent::Plague => "Plague",
        AudioEvent::AltarWave => "AltarWave",
        AudioEvent::AltarMend => "AltarMend",
        AudioEvent::AltarBreak => "AltarBreak",
        AudioEvent::RiftBreach => "RiftBreach",
        AudioEvent::RiftClose => "RiftClose",
        AudioEvent::Volley03 => "Volley03",
        AudioEvent::Volley07 => "Volley07",
        AudioEvent::Volley08 => "Volley08",
        AudioEvent::Volley11 => "Volley11",
        AudioEvent::Volley15 => "Volley15",
        AudioEvent::Volley16 => "Volley16",
        AudioEvent::Kamikaze05 => "Kamikaze05",
        AudioEvent::HoleWarn => "HoleWarn",
        AudioEvent::HoleLive => "HoleLive",
        AudioEvent::Twins => "Twins",
        AudioEvent::Absorb => "Absorb",
        AudioEvent::Nova => "Nova",
        AudioEvent::Echo => "Echo",
        AudioEvent::Magma => "Magma",
        AudioEvent::Cage => "Cage",
        AudioEvent::BurningShell => "BurningShell",
        AudioEvent::Meteor => "Meteor",
        AudioEvent::HeroRage => "HeroRage",
        AudioEvent::Call01 => "Call01",
        AudioEvent::Call02 => "Call02",
        AudioEvent::Call03 => "Call03",
        AudioEvent::Call04 => "Call04",
        AudioEvent::Call05 => "Call05",
        AudioEvent::Call06 => "Call06",
        AudioEvent::Call07 => "Call07",
        AudioEvent::Call08 => "Call08",
        AudioEvent::Call09 => "Call09",
        AudioEvent::Call10 => "Call10",
        AudioEvent::Call11 => "Call11",
        AudioEvent::Call12 => "Call12",
        AudioEvent::Call13 => "Call13",
        AudioEvent::Call14 => "Call14",
        AudioEvent::Call15 => "Call15",
        AudioEvent::Call16 => "Call16",
        AudioEvent::Call17 => "Call17",
        AudioEvent::Call18 => "Call18",
        AudioEvent::Build01 => "Build01",
        AudioEvent::Build02 => "Build02",
        AudioEvent::Build03 => "Build03",
        AudioEvent::Build04 => "Build04",
        AudioEvent::Build05 => "Build05",
        AudioEvent::Build06 => "Build06",
        AudioEvent::Build07 => "Build07",
        AudioEvent::Build08 => "Build08",
        AudioEvent::Build09 => "Build09",
        AudioEvent::Build10 => "Build10",
        AudioEvent::Build11 => "Build11",
        AudioEvent::Build12 => "Build12",
        AudioEvent::Build13 => "Build13",
        AudioEvent::Build14 => "Build14",
        AudioEvent::Build15 => "Build15",
        AudioEvent::Build16 => "Build16",
    }
}
fn damagenotice(v: DamageNotice) -> &'static str {
    match v {
        DamageNotice::BossProjectile => "BossProjectile",
        DamageNotice::BossExplosion => "BossExplosion",
        DamageNotice::StructureQueued => "StructureQueued",
        DamageNotice::StructureProjectile => "StructureProjectile",
        DamageNotice::Critical => "Critical",
    }
}

/// Diagnostic side stream, NOT part of the authoritative world digest.
/// Allocate once per observed interval or let a caller provide a fresh side stream.
/// Forward the sink's actual enabled bit, not the presence of an observer.
pub(super) struct TraceSink<'a> {
    pub(super) inner: &'a mut dyn PresentationSink,
    pub(super) trace: &'a mut Fields,
    pub(super) ordinal: &'a mut u64,
}
impl TraceSink<'_> {
    fn next(&mut self) -> String {
        let p = format!("presentation[{}]", *self.ordinal);
        *self.ordinal = self.ordinal.checked_add(1).expect("presentation ordinal overflow");
        p
    }
}
impl PresentationSink for TraceSink<'_> {
    fn enabled(&self) -> bool { self.inner.enabled() }
    fn mob_defeated(&mut self, pos: Vec2, radius: f32, id: usize) {
        let p = self.next();
        let out = &mut *self.trace;
        out.put(format!("{p}.kind"), Atom::Text("MobDefeated".into()));
        out.vec2(&format!("{p}.pos"), pos);
        out.bits(format!("{p}.radius"), radius);
        out.index(format!("{p}.id"), id);
        self.inner.mob_defeated(pos, radius, id);
    }
    fn emit(&mut self, event: PresentationEvent<'_>) {
        let p = self.next();
        let out = &mut *self.trace;
        let kind = match &event {
            PresentationEvent::Damage { pos, amount, kind } => {
                out.vec2(&format!("{p}.pos"), *pos);
                out.bits(format!("{p}.amount"), *amount);
                out.put(format!("{p}.notice"), Atom::Text(damagenotice(*kind).into()));
                "Damage"
            }
            PresentationEvent::Text { pos, text, tint: color, scale } => {
                out.vec2(&format!("{p}.pos"), *pos);
                out.put(format!("{p}.text"), Atom::Text(text.to_string()));
                out.put(format!("{p}.tint"), Atom::Text(tint(*color).into()));
                out.bits(format!("{p}.scale"), *scale);
                "Text"
            }
            PresentationEvent::Burst { pos, count, tint: color, speed } => {
                out.vec2(&format!("{p}.pos"), *pos);
                out.index(format!("{p}.count"), *count);
                out.put(format!("{p}.tint"), Atom::Text(tint(*color).into()));
                out.bits(format!("{p}.speed"), *speed);
                "Burst"
            }
            PresentationEvent::Audio(v) => {
                out.put(format!("{p}.audio"), Atom::Text(audioevent(*v).into()));
                "Audio"
            }
            PresentationEvent::Shake(v) => { out.bits(format!("{p}.amount"), *v); "Shake" }
            PresentationEvent::Age(v) => { out.bits(format!("{p}.dt"), *v); "Age" }
            PresentationEvent::Cue(v) => {
                let kind = match v {
                    Cue::Dash { from, to } => {
                        out.vec2(&format!("{p}.from"), *from);
                        out.vec2(&format!("{p}.to"), *to);
                        "Dash"
                    }
                    Cue::MeditationSpark { pos } => { out.vec2(&format!("{p}.pos"), *pos); "MeditationSpark" }
                    Cue::MushroomSpores { pos, radius } => {
                        out.vec2(&format!("{p}.pos"), *pos);
                        out.bits(format!("{p}.radius"), *radius);
                        "MushroomSpores"
                    }
                    Cue::Miasma { pos } => { out.vec2(&format!("{p}.pos"), *pos); "Miasma" }
                    Cue::SoulLinkSpark { pos, toward } => {
                        out.vec2(&format!("{p}.pos"), *pos);
                        out.vec2(&format!("{p}.toward"), *toward);
                        "SoulLinkSpark"
                    }
                    Cue::HitSpark { pos, tint: color } => {
                        out.vec2(&format!("{p}.pos"), *pos);
                        out.put(format!("{p}.tint"), Atom::Text(tint(*color).into()));
                        "HitSpark"
                    }
                };
                out.put(format!("{p}.cue"), Atom::Text(kind.into()));
                "Cue"
            }
        };
        out.put(format!("{p}.kind"), Atom::Text(kind.into()));
        // Preserve the original event, lifetimes and ordering, including ungated callbacks.
        self.inner.emit(event);
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::NoPresentation;

    #[derive(Default)]
    struct Enabled(Vec<&'static str>);
    impl PresentationSink for Enabled {
        fn enabled(&self) -> bool { true }
        fn mob_defeated(&mut self, _: Vec2, _: f32, _: usize) { self.0.push("death"); }
        fn emit(&mut self, event: PresentationEvent<'_>) {
            self.0.push(match event {
                PresentationEvent::Audio(_) => "audio",
                PresentationEvent::Damage { .. } => "damage",
                _ => panic!("unplanned test event"),
            });
        }
    }
    fn send_pair(sink: &mut dyn PresentationSink, reversed: bool) {
        if reversed { sink.push_audio(AudioEvent::BossHit); }
        sink.damage(Vec2::ZERO, -0.0, DamageNotice::BossProjectile);
        if !reversed { sink.push_audio(AudioEvent::BossHit); }
        sink.mob_defeated(Vec2::X, 3.0, 17);
    }
    #[test]
    fn diagnostic_wrapper_forwards_once_and_keeps_callback_order() {
        let mut plain = Enabled::default();
        send_pair(&mut plain, false);
        let mut seen = Enabled::default();
        let mut fields = Fields::default();
        let mut ordinal = 0;
        send_pair(&mut TraceSink { inner: &mut seen, trace: &mut fields, ordinal: &mut ordinal }, false);
        assert_eq!(seen.0, plain.0);
        assert_eq!(ordinal, 3);
        assert!(fields.0.iter().any(|f| f.path == "presentation[0].amount" && f.value == Atom::F32Bits(0x8000_0000)));
        let mut reversed = Fields::default();
        let mut second = 0;
        send_pair(&mut TraceSink { inner: &mut seen, trace: &mut reversed, ordinal: &mut second }, true);
        assert_ne!(fields.0, reversed.0);
    }
    #[test]
    fn disabled_inner_only_records_unconditionally_forwarded_cleanup() {
        let mut sink = NoPresentation;
        let mut fields = Fields::default();
        let mut ordinal = 0;
        send_pair(&mut TraceSink { inner: &mut sink, trace: &mut fields, ordinal: &mut ordinal }, false);
        assert_eq!(ordinal, 1);
        assert!(fields.0.iter().any(|f| f.path == "presentation[0].id" && f.value == Atom::U64(17)));
    }
}
