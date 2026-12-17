//! Screen-only follow-through for living mobs. Damage popups are not a complete
//! damage source (DoT, auras etc.) and positions are not stable entity keys.
//! Use *net HP lost between two consecutive rendered observations*, by ID.
//! This deliberately does not invent a hit on spawn, return from culling,
//! a gap in guest interest, a heal, or a dead/despawned target.
use std::{cell::RefCell, collections::HashMap};

use crate::ecs::mobs::VisibleMobRef;
use macroquad::prelude::{Vec2, vec2};

pub(crate) mod feedback;
mod boss;
pub(crate) use boss::Brace;
use feedback::{MeterId, MeterTrack};

const RECOVER: f32 = 0.185;
const PEAK: f32 = 0.018;
const STOP: f32 = 0.046;
const RETURN: f32 = 0.122;
const CONTACT: f32 = 0.088;
const BRASS: f32 = 0.165;
const MAX_WIDEN: f32 = 6.;
const MAX_DIP: f32 = 10.;
const OVERSHOOT: f32 = 0.15;

#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct HitPose {
    amount: f32,
    pub(crate) facing: f32,
    pub(crate) glint: f32,
    pub contact: bool,
}

impl HitPose {
    fn sample(age: f32, strength: f32, direction: f32) -> Self {
        if !(0.0..RECOVER).contains(&age) {
            return Self::default();
        }
        // Start on contact even at low FPS; ease past neutral just once.
        let blend = |from: f32, to: f32, t: f32| from + (to - from) * (t * t * (3. - 2. * t));
        let pulse = if age < PEAK {
            blend(0.72, 1., age / PEAK)
        } else if age < STOP {
            // Hold the squash, not the world, the gait clock or the camera.
            1.
        } else if age < RETURN {
            blend(1., -OVERSHOOT, (age - STOP) / (RETURN - STOP))
        } else {
            blend(-OVERSHOOT, 0., (age - RETURN) / (RECOVER - RETURN))
        };
        let amount = pulse * strength;
        Self {
            amount,
            facing: direction,
            glint: if strength >= 0.66 {
                (1. - age / BRASS).max(0.)
            } else {
                0.
            },
            contact: age < CONTACT,
        }
    }

    /// Offset and destination size in world coordinates, before the usual jazz
    /// rotation. Keep the bottom edge planted; never move the shadow or hitbox.
    #[inline]
    pub fn geometry(self, width: f32, height: f32) -> (Vec2, Vec2) {
        let dip = self.amount * (height * 0.23).min(MAX_DIP);
        let widen = self.amount * (width * 0.155).min(MAX_WIDEN);
        (vec2(0., dip * 0.5), vec2(width + widen, height - dip))
    }

    #[cfg(any(test, feature = "allocation-profile"))]
    pub fn bounds(sin_limit: f32) -> Vec2 {
        let x = MAX_WIDEN * 0.5;
        let y = MAX_DIP * OVERSHOOT;
        // The small shoulder fan can extend beyond the resting silhouette.
        vec2(x + sin_limit * y, y + sin_limit * x).max(Vec2::splat(14.))
    }
}

#[derive(Copy, Clone)]
struct Track {
    id: usize,
    started: f64,
    hp: f32,
    max: f32,
    strength: f32,
    direction: f32,
    seen: u32,
    tier: u8,
}

/// Lifetime: one presentation, independent of World, RNG, training, or wire data.
/// Never index a vector with an arbitrary network ID. No per-hit allocations.
#[derive(Default)]
pub(crate) struct MobHits {
    pub(super) finishes: Vec<feedback::Finish>,
    tracks: Vec<Track>,
    meters: HashMap<MeterId, MeterTrack>,
    players: boss::Players,
    slots: HashMap<usize, usize>,
    cursor: usize,
    serial: u32,
    submissions: usize,
    now: f64,
}

pub(crate) type HitStore = RefCell<MobHits>;

impl MobHits {
    pub fn reset(&mut self) {
        self.finishes.clear();
        self.tracks.clear();
        self.meters.clear();
        self.players = boss::Players::default();
        self.slots.clear();
        self.cursor = 0;
        self.submissions = 0;
    }

    pub fn begin(&mut self, now: f64) {
        // Amortize reclamation as mobs leave the viewport; a skipped observation
        // breaks continuity immediately via serial, not on the next prune.
        if self.tracks.len() > self.submissions + self.submissions / 3 + 64 {
            self.tracks.retain(|entry| entry.seen == self.serial);
            self.slots.clear();
            self.slots
                .extend(self.tracks.iter().enumerate().map(|(i, t)| (t.id, i)));
        }
        self.submissions = 0;
        self.cursor = 0;
        if self.serial.is_multiple_of(64) {
            self.reclaim_meters();
        }
        self.serial = self.serial.wrapping_add(1);
        if self.serial == 0 || now < self.now || now - self.now > 1.25 {
            self.reset();
        }
        self.now = now;
        self.advance_finishes();
    }

    #[inline]
    pub fn observe(&mut self, mob: VisibleMobRef<'_>) -> HitPose {
        let hp = mob.health.current;
        let max = mob.health.max;
        if !hp.is_finite() || hp <= 0. || !max.is_finite() || max <= 0. {
            return HitPose::default();
        }
        self.submissions += 1;
        let fresh = Track {
            id: mob.id,
            started: f64::NEG_INFINITY,
            hp,
            max,
            strength: 0.,
            direction: 0.,
            seen: self.serial,
            tier: mob.tier,
        };
        // Most of a draw list is submitted in the same order. Check the ID
        // before taking the contiguous fast path; compaction/reordering is OK.
        let slot = if self.tracks.get(self.cursor).is_some_and(|t| t.id == mob.id) {
            self.cursor
        } else {
            *self.slots.entry(mob.id).or_insert_with(|| {
                let slot = self.tracks.len();
                self.tracks.push(fresh);
                slot
            })
        };
        self.cursor = slot + 1;
        let track = &mut self.tracks[slot];
        if track.seen.wrapping_add(1) != self.serial || track.tier != mob.tier || track.max != max {
            *track = fresh;
            return HitPose::default();
        }
        track.seen = self.serial;
        let lost = track.hp - hp;
        track.hp = hp;
        let mut age = (self.now - track.started) as f32;
        if lost > 0. {
            let fraction = lost / max;
            // Avoid locking constantly burning/poisoned mobs in the contact pose.
            // A substantial new hit can interrupt the recovery a little earlier.
            let cooldown = if fraction >= 0.08 { 0.105 } else { 0.300 };
            if age >= cooldown {
                track.strength = (0.61 + fraction * 2.6).min(1.);
                // Face the accent with the target. This is not a source vector.
                track.direction = if mob.vel.x < -0.1 { -1. } else { 1. };
                track.started = self.now;
                age = 0.;
            }
        }
        HitPose::sample(age, track.strength, track.direction)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ecs::{
            mobs::MobTable,
            world::{MobEntity, World},
        },
        network::{client_projection::ClientProjection, snapshot::WorldSnapshot},
        window_presentation::{PresentationState, RenderFrame},
    };

    fn fixture(id: usize, tier: u8) -> MobTable {
        let mut mobs = MobTable::with_capacity(1);
        mobs.push(MobEntity::new_test(id, Vec2::ZERO, tier));
        mobs
    }

    fn step(track: &mut MobHits, mobs: &MobTable, now: f64) -> HitPose {
        track.begin(now);
        track.observe(mobs.visible().row(0))
    }

    #[test]
    fn lifelike_curve_mirrors_stays_grounded_and_returns_for_every_tier() {
        for tier in 1..=18 {
            let mut mobs = fixture(1, tier);
            let (w, h) = crate::render::sprites::mob_sprite_dimensions(mobs.visible().row(0));
            for sign in [-1., 1.] {
                let mut hits = MobHits::default();
                mobs.row_mut(0).vel.x = sign * 32.;
                mobs.row_mut(0).health.current = 100.;
                let baseline = step(&mut hits, &mobs, 0.);
                assert_eq!(baseline.geometry(w, h), (Vec2::ZERO, vec2(w, h)));
                mobs.row_mut(0).health.take_damage(25.);
                let contact = step(&mut hits, &mobs, 1.);
                assert!(contact.contact && contact.facing == sign && contact.glint > 0.);
                // Keep the accent fixed for a single beat even on a gait reversal.
                mobs.row_mut(0).vel.x = -sign * 32.;
                let peak = step(&mut hits, &mobs, 1.032);
                assert!(peak.amount > contact.amount && peak.contact);
                let (offset, size) = peak.geometry(w, h);
                assert_eq!(offset.x, 0.);
                assert_eq!(peak.facing, sign);
                assert!(size.x > w && size.y < h);
                assert_eq!(peak.amount, step(&mut hits, &mobs, 1.045).amount);
                for zoom in [0.40, 0.95, 2.0] {
                    assert!((zoom * (offset.y + size.y * 0.5 - h * 0.5)).abs() < 0.0001);
                    assert!((h - size.y) * zoom > 1.);
                }
                let bounce = step(&mut hits, &mobs, 1.122);
                assert!(!bounce.contact && bounce.amount < 0.);
                let rest = step(&mut hits, &mobs, 1.186);
                assert_eq!(rest.geometry(w, h), (Vec2::ZERO, vec2(w, h)));
                assert!(!rest.contact);
            }
        }
    }

    #[test]
    fn spawn_heal_status_immunity_and_lethal_damage_do_not_start_a_hit() {
        let mut mobs = fixture(13, 3);
        let mut hits = MobHits::default();
        mobs.row_mut(0).health.current = 72.;
        assert_eq!(step(&mut hits, &mobs, 0.).amount, 0.);
        mobs.row_mut(0).health.heal(3.);
        assert_eq!(step(&mut hits, &mobs, 0.05).amount, 0.);
        let m = mobs.row_mut(0);
        m.status.apply_freeze(2.);
        m.status.apply_burn(1., 99.);
        m.resistances.fire_res = 1.;
        m.status
            .tick_damage(m.health, m.resistances, m.last_hit_boss_id, 0.05);
        assert_eq!(m.health.current, 75.);
        assert_eq!(step(&mut hits, &mobs, 0.1).amount, 0.);
        mobs.row_mut(0).health.take_damage(0.);
        assert_eq!(step(&mut hits, &mobs, 0.15).amount, 0.);
        mobs.row_mut(0).health.take_damage(120.);
        assert_eq!(step(&mut hits, &mobs, 0.20).amount, 0.);
        mobs.row_mut(0).health.current = 11.;
        assert_eq!(step(&mut hits, &mobs, 0.25).amount, 0.);
    }

    #[test]
    fn dot_does_not_pin_contact_but_a_large_follow_up_retriggers() {
        let mut mobs = fixture(9, 2);
        let mut hits = MobHits::default();
        step(&mut hits, &mobs, 0.);
        mobs.row_mut(0).status.apply_poison(1., 10.);
        let mut phases = Vec::new();
        for i in 1..=5 {
            let m = mobs.row_mut(0);
            m.status
                .tick_damage(m.health, m.resistances, m.last_hit_boss_id, 0.05);
            phases.push(step(&mut hits, &mobs, f64::from(i) * 0.05));
        }
        assert!(phases[0].contact && phases[1].contact && !phases[2].contact);
        assert!(phases[3].amount < 0. && phases[4].amount == 0.);
        mobs.row_mut(0).health.take_damage(12.);
        assert!(step(&mut hits, &mobs, 0.26).contact);
    }

    #[test]
    fn tracks_match_stable_id_not_draw_slot_and_never_guess_on_reentry() {
        let mut mobs = fixture(usize::MAX - 5, 1);
        let mut hits = MobHits::default();
        mobs.push(MobEntity::new_test(2, Vec2::ZERO, 1));
        mobs.row_mut(1).health.current = 10.;
        hits.begin(0.);
        for m in mobs.visible().iter() {
            assert!(!hits.observe(m).contact);
        }
        mobs.swap(0, 1);
        mobs.row_mut(1).health.take_damage(8.);
        hits.begin(0.05);
        assert!(!hits.observe(mobs.visible().row(0)).contact);
        assert!(hits.observe(mobs.visible().row(1)).contact);
        hits.begin(0.1); // Neither mob visible in this frame.
        mobs.row_mut(1).health.take_damage(9.);
        hits.begin(0.15);
        assert_eq!(hits.observe(mobs.visible().row(1)).amount, 0.);
        assert_eq!(hits.tracks.len(), 2);
    }

    fn view(frame: RenderFrame<'_>, time: f64) -> HitPose {
        let mut hits = frame.mob_hits.unwrap().borrow_mut();
        hits.begin(time);
        hits.observe(frame.state.mobs.row(0))
    }

    #[test]
    fn host_guest_share_hp_semantics_and_wire_does_not_include_transient_state() {
        let mut world = World::seeded(7, true);
        let at = world.bosses.boss_pos[0];
        world.mobs.push(MobEntity::new_test(2, at, 3));
        let mut host = PresentationState::interactive();
        let mut guest = ClientProjection::default();
        let start = std::time::Instant::now();
        let snapshot = |w: &World, seq| WorldSnapshot::from_frame(&w.replication_frame(), seq);
        assert!(guest.accept(snapshot(&world, 1), 1, start));
        assert_eq!(view(guest.render_frame(), 0.).amount, 0.);
        assert_eq!(view(host.authority_frame(&world), 0.).amount, 0.);
        world.simulation_tick += 1;
        world.mobs.row_mut(0).health.take_damage(14.);
        let before = snapshot(&world, 2);
        assert!(guest.accept(
            before.clone(),
            1,
            start + std::time::Duration::from_millis(50)
        ));
        let a = view(host.authority_frame(&world), 0.05);
        let b = view(guest.render_frame(), 0.05);
        assert!(a.contact && b.contact && a.amount == b.amount);
        assert_eq!(
            postcard::to_stdvec(&before).unwrap(),
            postcard::to_stdvec(&snapshot(&world, 2)).unwrap()
        );
        world.simulation_tick += 2;
        world.mobs.row_mut(0).health.take_damage(8.);
        assert!(guest.accept(
            snapshot(&world, 4),
            1,
            start + std::time::Duration::from_millis(150)
        ));
        assert_eq!(view(guest.render_frame(), 0.15).amount, 0.);
        host.set_suppressed(true);
        assert!(host.authority_frame(&world).mob_hits.is_none());
        host.set_suppressed(false);
        assert_eq!(view(host.authority_frame(&world), 0.16).amount, 0.);
    }

    #[test]
    fn real_ticks_match_without_rendering_and_do_not_allocate_hit_history_headless() {
        use crate::ecs::systems::tick::step_match_with_presentation;
        let run = |headless| {
            let mut world = World::seeded(537, headless);
            let mut mob = MobEntity::new_test(90, world.bosses.boss_pos[0] + vec2(170., 50.), 3);
            mob.status.apply_poison(3., 8.);
            world.mobs.push(mob);
            let mut state = PresentationState::default();
            state.set_suppressed(headless);
            let mut saw_hit = false;
            let mut checkpoints = Vec::new();
            for i in 0..48 {
                step_match_with_presentation(&mut state, &mut world, None, |_, _| {}).unwrap();
                let frame = state.authority_frame(&world);
                if let Some(store) = frame.mob_hits {
                    let mut history = store.borrow_mut();
                    history.begin(i as f64 * 0.05);
                    for m in frame.state.mobs.iter() {
                        saw_hit |= history.observe(m).contact;
                    }
                }
                let snapshot = WorldSnapshot::from_frame(&world.replication_frame(), i);
                checkpoints.push((
                    postcard::to_stdvec(&snapshot).unwrap(),
                    world.simulation_rng_preview(),
                ));
            }
            assert_eq!(saw_hit, !headless);
            if headless {
                state.set_suppressed(false);
                let history = state.mob_hits().unwrap().borrow();
                assert_eq!(history.tracks.capacity(), 0);
                assert_eq!(history.slots.capacity(), 0);
                assert_eq!(history.meters.capacity(), 0);
            }
            checkpoints
        };
        let (live, quiet) = (run(false), run(true));
        for (tick, (a, b)) in live.iter().zip(quiet.iter()).enumerate() {
            assert_eq!(a.1, b.1, "RNG at tick {tick}");
            assert!(a.0 == b.0, "replication snapshot at tick {tick}");
        }
    }

    #[test]
    fn the_entire_contact_preserves_position_velocity_hp_and_ground_anchor() {
        use super::feedback::{Meter, MeterId};
        let mut world = World::seeded(777, false);
        let mut target = MobEntity::new_test(91, vec2(129., 300.), 4);
        target.vel = vec2(52., -13.);
        world.mobs.push(target);
        let state = PresentationState::interactive();
        view(state.authority_frame(&world), 0.);
        world.mobs.row_mut(0).health.take_damage(20.);
        let wire = || {
            postcard::to_stdvec(&WorldSnapshot::from_frame(&world.replication_frame(), 1)).unwrap()
        };
        let packet = wire();
        let rand = world.simulation_rng_preview();
        let frame = state.authority_frame(&world);
        let mob = frame.state.mobs.row(0);
        let snapshot = (mob.pos, mob.vel, mob.health.current, mob.radius);
        let (w, h) = crate::render::sprites::mob_sprite_dimensions(mob);
        for ms in 0..=220 {
            let pose = view(state.authority_frame(&world), 0.1 + ms as f64 * 0.001);
            let bar = Meter::observe(
                frame.mob_hits,
                MeterId::Mob(mob.id, 4),
                mob.health.current,
                mob.health.max,
            );
            assert_eq!(bar.target, mob.health.current / mob.health.max);
            let (offset, size) = pose.geometry(w, h);
            assert_eq!(offset.x, 0.);
            assert!((offset.y + size.y * 0.5 - h * 0.5).abs() < 1e-5);
            if ms == 0 {
                assert!(pose.contact && pose.glint > 0.);
            }
            if ms >= 186 {
                assert_eq!((offset, size), (Vec2::ZERO, vec2(w, h)));
            }
        }
        assert_eq!(snapshot, (mob.pos, mob.vel, mob.health.current, mob.radius));
        assert_eq!(rand, world.simulation_rng_preview());
        assert_eq!(packet, wire());
    }

    #[test]
    fn actual_fatal_cleanup_emits_once_even_without_a_drawn_survivor() {
        use crate::ecs::systems::combat::update_combat_with_presentation;
        use anti_vs_sim::presentation::PresentationSink;
        let run = |headless| {
            let mut w = World::seeded(808, headless);
            let mut m = MobEntity::new_test(7, w.bosses.boss_pos[0] + Vec2::X * 180., 1);
            m.health.take_damage(100.);
            w.mobs.push(m);
            let mut state = PresentationState::default();
            state.set_suppressed(headless);
            for _ in 0..2 {
                // Loot rolls use the authoritative random stream in normal play.
                w.run_authoritative(|world| update_combat_with_presentation(&mut state, world, 0.05));
            }
            assert!(w.mobs.is_empty());
            if let Some(store) = state.mob_hits() {
                let mut h = store.borrow_mut();
                h.begin(0.);
                assert_eq!(h.finishes.len(), 1);
                h.begin(0.18);
                assert_eq!(h.finishes.len(), 1);
                h.begin(0.30);
                assert!(h.finishes.is_empty());
            }
            state.set_suppressed(false);
            if headless {
                assert_eq!(state.mob_hits().unwrap().borrow().finishes.capacity(), 0);
            }
            for i in 0..4000 { state.mob_defeated(Vec2::X * (i as f32 * 32.),10.,i); }
            assert!(state.mob_hits().unwrap().borrow().finishes.len() <= 32);
            state.reset_mob_hits();
            assert!(state.mob_hits().unwrap().borrow().finishes.is_empty());
            (w.simulation_rng_preview(), postcard::to_stdvec(&WorldSnapshot::from_frame(&w.replication_frame(), 0)).unwrap())
        };
        assert_eq!(run(true),run(false));
    }

    #[test]
    fn reclaimed_history_does_not_grow_with_total_spawn_count() {
        let mut hits = MobHits::default();
        for i in 0..500 {
            let mobs = fixture(1000 + i, 1);
            assert!(!step(&mut hits, &mobs, i as f64).contact);
        }
        assert!(hits.tracks.len() <= 66);
    }

    #[test]
    #[ignore = "manual release-mode CPU probe, not FPS"]
    fn observer_cpu_probe() {
        use std::{hint::black_box, time::Instant};
        let mut mobs = MobTable::with_capacity(20000);
        for i in 0..20000 {
            mobs.push(MobEntity::new_test(i, Vec2::ZERO, 1 + (i % 18) as u8));
        }
        let mut hits = MobHits::default();
        let mut samples = Vec::new();
        for n in 0..110 {
            if n % 3 == 0 {
                for slot in (0..20000).step_by(10) {
                    mobs.row_mut(slot).health.take_damage(0.25);
                }
            }
            let start = Instant::now();
            hits.begin(n as f64 / 60.);
            for mob in mobs.visible().iter() {
                black_box(hits.observe(mob).geometry(32., 32.));
            }
            if n >= 10 {
                samples.push(start.elapsed().as_micros());
            }
        }
        samples.sort_unstable();
        eprintln!(
            "20000 visible, 10% losing HP at 20 Hz: p50 {} us, p95 {} us, observer + geometry only",
            samples[49], samples[94]
        );
    }
}
