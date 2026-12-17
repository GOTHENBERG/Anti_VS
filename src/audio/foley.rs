//! Window-only foley. A reservation outlives its decoded take, so an
//! overloaded match cannot stack the same transient on adjacent ticks.
//! The music stream is neither queried nor modified here.
use super::AudioEvent;

const COUNT: usize = AudioEvent::ALL.len();

#[derive(Clone, Copy, Default)]
struct Voice {
    release: f64,
    gain: f32,
    plays: usize,
}

pub(super) struct Foley {
    lanes: [Voice; COUNT],
    last_contact: [f64; COUNT],
}

impl Default for Foley {
    fn default() -> Self {
        Self { lanes: [Voice::default(); COUNT], last_contact: [f64::NEG_INFINITY; COUNT] }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Take {
    pub gain: f32,
    pub alternate: bool,
}

impl Foley {
    /// Seconds on the presentation clock, not on the simulation timeline.
    /// Durations include a little decoder padding. The cap is the sum of
    /// *playback gains*, not a limiter on the user's master/music output.
    pub fn admit(&mut self, e: AudioEvent, t: f64, volume: f32) -> Option<Take> {
        use AudioEvent::*;
        let i = e as usize;
        if !t.is_finite() || !volume.is_finite() || volume <= 0. {
            return None;
        }
        // Sustained damage is one gesture. Wait for a break, not for the
        // sample to end. The continuous contact keys are edge-gated even
        // when pressure denies them a voice; stale hits are never replayed.
        if matches!(e, BladeSquall | HolyHammer | LightBastion | AegisOrbiters
            | InvincibleBastion | SacredScriptures | InfernalLiturgy | LinkContact) {
            let previous = std::mem::replace(&mut self.last_contact[i], t);
            if t >= previous && t - previous < 0.245 { return None; }
        }
        if self.lanes[i].release > t { return None; }
        // Allow room for state changes and feedback above a bed of attacks.
        let (level, ms, cap) = match e {
            BossHit => (0.67, 310, 0.94),
            BossDash => (0.59, 276, 0.94),
            BossLevelUp => (0.72, 612, 0.94),
            BossDeath => (0.84, 930, 1.04),
            BladeSlash => (0.46, 240, 0.60),
            FireBlast => (0.51, 290, 0.60),
            LaserBeam => (0.42, 290, 0.60),
            ArcaneScepter => (0.38, 257, 0.60),
            LightningStrike => (0.46, 271, 0.60),
            IceFreeze => (0.35, 286, 0.60),
            RocketSwarm => (0.45, 332, 0.60),
            SummonMob => (0.53, 305, 0.78),
            AltarBuild => (0.66, 412, 0.78),
            UpgradeGrade => (0.53, 360, 0.84),
            UiClick => (0.48, 92, 1.04),
            BookOpen => (0.38, 261, 1.04),
            BookClose => (0.60, 249, 1.04),
            ObeliskActivate => (0.70, 821, 0.94),
            key => {
                let item = super::row(key)?;
                let cap = [0.90, 0.72, 0.59, 0.45][item.priority as usize];
                (item.gain, i32::from(item.ms) + 34, cap)
            }
        };
        let mut count = 0;
        let mut held = 0.;
        let mut ambient = 0;
        for (i, v) in self.lanes.iter().enumerate() {
            if v.release <= t { continue; }
            count += 1;
            held += v.gain;
            if super::rank(AudioEvent::ALL[i]) == 3 { ambient += 1; }
        }
        if let Some(item) = super::row(e) {
            // Mixer crowd limits independent of the user's chosen volume.
            if count >= [8, 5, 4, 3][item.priority as usize]
                || (item.priority == 3 && ambient >= 1)
            {
                return None;
            }
        }
        // Only soften newly arriving background voices, never alter a live
        // sound, the music, or either persisted volume control. No RNG calls.
        let bed = if cap <= 0.60 {
            1. / (1. + 0.19 * count as f32)
        } else {
            1.
        };
        let lane = &mut self.lanes[i];
        let variation = [1., 0.89, 0.96, 0.84, 0.93, 0.98][lane.plays % 6];
        let requested = volume.min(1.) * level * variation * bed;
        let gain = requested.min(cap - held);
        if gain <= 0.0005 {
            return None;
        }
        let alternate = lane.plays % 2 == 1 && (matches!(e, BossHit | BossDash)
            || super::row(e).is_some_and(|item| item.alternate.is_some()));
        lane.plays = lane.plays.wrapping_add(1);
        lane.release = t + f64::from(ms) / 1000.;
        lane.gain = gain;
        Some(Take { gain, alternate })
    }
}

/// The authoritative frame already has exact counters for applied hits.
/// Never infer a hit from culling, a toast, input, a replicated snapshot,
/// poison ticks, a change in maximum HP or an entity leaving the match.
#[derive(Clone, Copy)]
pub(crate) struct HitStamp {
    id: u8,
    melee: usize,
    ranged: usize,
    alive: bool,
}

impl HitStamp {
    pub(crate) fn primary(boss: crate::ecs::bosses::BossRef<'_>) -> Self {
        let totals = &boss.boss_inventory.damage_stats;
        Self {
            id: boss.id,
            melee: totals.melee_hits_count,
            ranged: totals.ranged_hits_count,
            alive: boss.boss_health.is_alive(),
        }
    }

    pub(crate) fn struck_since(self, previous: Self) -> bool {
        self.id == previous.id
            && self.alive
            && previous.alive
            && (self.melee > previous.melee || self.ranged > previous.ranged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AudioEvent::*;

    const ALL: [AudioEvent; super::super::VELVET] = [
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
    ];

    #[test]
    fn extended_catalog_has_real_variants_and_bounded_repeats() {
        for &event in &AudioEvent::ALL[super::super::VELVET..] {
            let mut f = Foley::default();
            assert!(f.admit(event, 0., 0.).is_none());
            assert!(!f.admit(event, 0., 0.1).unwrap().alternate);
            assert!(f.admit(event, 0.01, 0.1).is_none());
            assert_eq!(f.admit(event, 1., 0.1).unwrap().alternate,
                       super::super::row(event).unwrap().alternate.is_some());
        }
        let mut f = Foley::default();
        assert!(f.admit(HolyHammer, 0., 0.1).is_some());
        for n in 1..=150 {
            assert!(f.admit(HolyHammer, n as f64 / 20., 0.1).is_none());
        }
        assert!(f.admit(HolyHammer, 8., 0.1).is_some());
        let mut f = Foley::default();
        assert!(f.admit(Volley07, 0., 0.1).is_some());
        assert!(f.admit(Volley11, 0., 0.1).is_none());
        assert!(f.admit(Cage, 0., 0.1).is_some());
    }

    #[test]
    fn no_audio_or_sequence_changes_for_silence() {
        let mut f = Foley::default();
        for e in ALL {
            assert!(f.admit(e, 0., 0.).is_none());
            assert!(f.admit(e, 0., f32::NAN).is_none());
            let first = f.admit(e, 0., 0.1).expect("normal level");
            assert!(!first.alternate && first.gain > 0.);
            assert!(f.admit(e, 0.01, 0.1).is_none());
        }
    }

    #[test]
    fn materials_change_and_hit_does_not_rattle_every_tick() {
        let mut f = Foley::default();
        for e in [BossHit, BossDash] {
            assert!(!f.admit(e, 0., 0.1).unwrap().alternate);
            assert!(f.admit(e, 0.25, 0.1).is_none());
            assert!(f.admit(e, 0.35, 0.1).unwrap().alternate);
            assert!(!f.admit(e, 0.70, 0.1).unwrap().alternate);
        }
    }

    #[test]
    fn reserve_ui_headroom_in_a_full_scale_storm() {
        let mut f = Foley::default();
        for e in [BladeSlash, FireBlast, LaserBeam, ArcaneScepter, IceFreeze] {
            let _ = f.admit(e, 0., 1.);
        }
        assert!(f.admit(BossHit, 0., 1.).is_some());
        assert!(f.admit(UiClick, 0., 1.).is_some());
        for n in 1..=1000 {
            let now = n as f64 / 60.;
            for e in ALL {
                let _ = f.admit(e, now, 1.);
            }
            let sum: f32 = f
                .lanes
                .iter()
                .filter(|v| v.release > now)
                .map(|v| v.gain)
                .sum();
            assert!(sum <= 1.041);
        }
    }

    #[test]
    fn positive_counters_of_the_same_living_player_only() {
        let p = HitStamp {
            id: 1,
            melee: 7,
            ranged: 3,
            alive: true,
        };
        assert!(!p.struck_since(p));
        assert!(HitStamp { melee: 8, ..p }.struck_since(p));
        assert!(HitStamp { ranged: 4, ..p }.struck_since(p));
        assert!(
            !HitStamp {
                id: 2,
                ranged: 4,
                ..p
            }
            .struck_since(p)
        );
        assert!(
            !HitStamp {
                alive: false,
                ranged: 4,
                ..p
            }
            .struck_since(p)
        );
        assert!(!HitStamp { ranged: 4, ..p }.struck_since(HitStamp { alive: false, ..p }));
    }
}
