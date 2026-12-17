//! Player bodies use the same contact timing as mobs, not the delayed HUD trail.
//! This is an observation of net HP, not a second source of damage events.
use super::{HitPose, MobHits};
use crate::ecs::{bosses::BossRef, world::MAX_BOSSES};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Brace {
    pub(crate) press: f32,
    pub(crate) glow: f32,
    pub(crate) spark: f32,
    pub(crate) flank: f32,
}

#[derive(Clone, Copy)]
struct Track {
    serial: u32,
    hp: f32,
    max: f32,
    guard: f32,
    contacts: usize,
    hazards: usize,
    start: f64,
    accent: f64,
    power: f32,
    flank: f32,
}

#[derive(Default)]
pub(super) struct Players([Option<Track>; MAX_BOSSES + 1]);

impl MobHits {
    /// One call per visible living player, before the depth-sorted body pass.
    /// Interest gaps, deaths, new max HP and revives do not replay stale hits.
    pub(crate) fn brace(&mut self, actor: BossRef<'_>) -> Brace {
        let Some(slot) = self.players.0.get_mut(usize::from(actor.id)) else {
            return Brace::default();
        };
        let hp = actor.boss_health.current;
        let max = actor.boss_health.max;
        let guard = actor.boss_invulnerable_timer;
        if !(hp > 0. && hp <= max && max.is_finite() && guard.is_finite()) {
            *slot = None;
            return Brace::default();
        }
        let stats = &actor.boss_inventory.damage_stats;
        let contacts = stats
            .melee_hits_count
            .saturating_add(stats.ranged_hits_count);
        let hazards = stats.hazard_hits_count;
        let last = slot.get_or_insert_with(|| Track {
            serial: self.serial,
            hp,
            max,
            guard,
            contacts,
            hazards,
            start: f64::NEG_INFINITY,
            accent: f64::NEG_INFINITY,
            power: 0.,
            flank: 0.,
        });
        if last.serial.wrapping_add(1) != self.serial || last.max != max || guard > last.guard {
            last.start = f64::NEG_INFINITY;
            last.accent = f64::NEG_INFINITY;
        } else if hp < last.hp {
            // Contact can tick at 20 Hz. A big second hit may interrupt recovery;
            // the shoulder fan is rarer. No simulated attacker or direction.
            let loss = (last.hp - hp) / max;
            let direct = contacts > last.contacts;
            let dot = !direct && hazards > last.hazards;
            let cooldown = if !dot && loss >= 0.08 { 0.105 } else { 0.300 };
            if self.now - last.start >= cooldown {
                last.start = self.now;
                // Guests don't carry damage counters. Their net loss still
                // deforms the armour, but doesn't claim a confirmed direct hit.
                last.power = if dot {
                    0.47
                } else {
                    (0.78 + 2.75 * loss).min(1.)
                };
                if direct && self.now - last.accent >= 0.5 {
                    last.accent = self.now;
                    // Stick with one shoulder during a turn.
                    let x = if actor.boss_vel.x.abs() > 0.1 {
                        actor.boss_vel.x
                    } else {
                        actor.boss_facing.x
                    };
                    last.flank = if x < 0. { 1. } else { -1. };
                }
            }
        }
        last.serial = self.serial;
        last.guard = guard;
        last.hp = hp;
        last.max = max;
        last.contacts = contacts;
        last.hazards = hazards;
        let shape = HitPose::sample((self.now - last.start) as f32, 1., 1.);
        Brace {
            press: shape.amount * last.power,
            glow: shape.glint * last.power,
            flank: if last.accent == last.start && shape.glint > 0. {
                last.flank
            } else {
                0.
            },
            spark: if last.accent == last.start {
                shape.glint
            } else {
                0.
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ecs::{
            systems::{
                combat::update_combat, movement::update_movement,
                tick::step_match_with_presentation,
            },
            world::MobEntity,
            world::World,
        },
        network::{client_projection::ClientProjection, snapshot::WorldSnapshot},
        window_presentation::{PresentationState, RenderFrame},
    };
    use std::time::{Duration, Instant};

    fn strike(w: &mut World, id: u8, amount: f32) {
        let slot = w.bosses.index_of(id).unwrap();
        w.bosses.boss_resistances[slot] = Default::default();
        let mut mob = MobEntity::new_test(77, w.bosses.boss_pos[slot], 2);
        mob.damage = amount * 20.;
        w.mobs.push(mob);
        w.rebuild_spatial_grid();
        update_combat(w, 0.05);
        w.mobs.clear();
    }

    fn at(h: &mut MobHits, w: &World, seconds: f64) -> Brace {
        h.begin(seconds);
        h.brace(w.bosses.row(0))
    }

    #[test]
    fn barrier_guard_no_loss_heal_death_and_revival_never_invent_contact() {
        let mut w = World::seeded(2, false);
        let mut h = MobHits::default();
        let idle = Brace::default();
        w.bosses.boss_inventory[0].astral_cloak_charges = 1;
        let start = w.bosses.boss_health[0].current;
        assert_eq!(at(&mut h, &w, 0.), idle);
        strike(&mut w, 1, 20.);
        assert_eq!(w.bosses.boss_inventory[0].astral_cloak_charges, 0);
        assert_eq!(w.bosses.boss_health[0].current, start);
        assert_eq!(at(&mut h, &w, 0.05), idle);
        w.bosses.boss_invulnerable_timer[0] = 0.5;
        strike(&mut w, 1, 20.);
        assert_eq!(w.bosses.boss_health[0].current, start);
        assert_eq!(at(&mut h, &w, 0.10), idle);
        w.bosses.boss_invulnerable_timer[0] = 0.;
        w.mobs.push(MobEntity::new_test(
            78,
            w.bosses.boss_pos[0] + macroquad::prelude::Vec2::X * 400.,
            2,
        ));
        update_combat(&mut w, 0.05);
        w.mobs.clear();
        assert_eq!(w.bosses.boss_health[0].current, start);
        strike(&mut w, 1, 0.);
        assert_eq!(at(&mut h, &w, 0.15), idle);
        strike(&mut w, 1, 12.);
        w.bosses.boss_health[0].heal(12.);
        assert_eq!(at(&mut h, &w, 0.2), idle);
        strike(&mut w, 1, 0.25);
        assert!(at(&mut h, &w, 0.25).press > 0.);
        strike(&mut w, 1, 10000.);
        assert!(!w.bosses.boss_health[0].is_alive());
        assert_eq!(at(&mut h, &w, 0.30), idle);
        w.bosses.boss_health[0].current = 100.;
        assert_eq!(at(&mut h, &w, 0.35), idle);
        w.bosses.boss_health[0].heal(20.);
        assert_eq!(at(&mut h, &w, 0.40), idle);
        w.bosses.boss_invulnerable_timer[0] = 1.;
        w.bosses.boss_health[0].current = 30.;
        assert_eq!(at(&mut h, &w, 0.45), idle);
    }

    #[test]
    fn visible_timing_and_burst_limits_are_independent_of_the_meter() {
        let mut w = World::seeded(2, false);
        let mut h = MobHits::default();
        w.bosses.boss_inventory[0].astral_cloak_charges = 0;
        at(&mut h, &w, 0.);
        strike(&mut w, 1, 3.);
        let frames = [0, 30, 60, 120, 185, 220].map(|ms| {
            w.bosses.boss_vel[0].x = if ms == 0 { -160. } else { 160. };
            at(&mut h, &w, 0.05 + f64::from(ms) * 0.001)
        });
        assert_eq!(frames[0].flank, frames[2].flank);
        assert!(frames[0].press > 0.5 && frames[0].spark > 0.);
        assert!(frames[1].press > frames[0].press && frames[2].press > 0.6);
        assert!(frames[3].press < 0. && frames[3].glow > 0.);
        assert_eq!(&frames[4..], &[Brace::default(); 2]);
        strike(&mut w, 1, 2.);
        assert_eq!(at(&mut h, &w, 0.30), Brace::default());
        strike(&mut w, 1, 4.);
        let repeated = at(&mut h, &w, 0.36);
        assert!(repeated.press > 0. && repeated.spark == 0.);
        strike(&mut w, 1, 140.);
        assert!(at(&mut h, &w, 0.46).press < 0.20);
        strike(&mut w, 1, 140.);
        assert!(at(&mut h, &w, 0.47).press > 0.65);
        h.begin(0.50); // culled for a frame
        strike(&mut w, 1, 3.);
        assert_eq!(at(&mut h, &w, 0.59), Brace::default());
        w.bosses.boss_health[0].max += 1.;
        strike(&mut w, 1, 4.);
        assert_eq!(at(&mut h, &w, 0.64), Brace::default());
        strike(&mut w, 1, 2.);
        assert_eq!(at(&mut h, &w, 0.50), Brace::default());
    }

    #[test]
    fn real_poison_pulses_are_soft_sparse_and_sparkless() {
        let mut w = World::seeded(2, false);
        let mut h = MobHits::default();
        w.bosses.boss_poison_dps[0] = 12.;
        w.bosses.boss_poison_timer[0] = 2.;
        at(&mut h, &w, 0.);
        let mut pulses = 0;
        for i in 1..=20 {
            update_movement(&mut w, 0.05);
            let b = at(&mut h, &w, f64::from(i) * 0.05);
            assert!(b.press < 0.5 && b.spark == 0.);
            if b.glow > 0.46 {
                pulses += 1;
            }
        }
        assert_eq!(
            w.bosses.boss_inventory[0].damage_stats.hazard_hits_count,
            20
        );
        assert!((3..=4).contains(&pulses));
    }

    fn observe(frame: RenderFrame<'_>, seconds: f64) -> Brace {
        let mut h = frame.mob_hits.unwrap().borrow_mut();
        h.begin(seconds);
        h.brace(frame.state.bosses.row(0))
    }

    #[test]
    fn id_survives_guest_rotation_but_not_loss_of_snapshot_continuity() {
        let mut w = World::seeded(2, false);
        assert!(w.add_coop_boss(
            8,
            w.bosses.boss_pos[0] + macroquad::prelude::Vec2::X * 200.,
            "ally",
            3
        ));
        w.bosses.boss_inventory[1].astral_cloak_charges = 0;
        let mut h = MobHits::default();
        let mut guest = ClientProjection::default();
        let now = Instant::now();
        let snapshot = |w: &World, n| WorldSnapshot::from_frame(&w.replication_frame(), n);
        assert!(guest.accept(snapshot(&w, 1), 8, now));
        assert_eq!(guest.bosses.id[0], 8);
        assert_eq!(observe(guest.render_frame(), 0.), Brace::default());
        h.begin(0.);
        for p in w.bosses.iter() {
            assert_eq!(h.brace(p), Brace::default());
        }
        strike(&mut w, 8, 28.);
        w.simulation_tick += 1;
        let packet = snapshot(&w, 2);
        h.begin(0.05);
        let ally = h.brace(w.bosses.row(1));
        assert_eq!(h.brace(w.bosses.row(0)), Brace::default());
        assert!(ally.press > 0. && ally.spark > 0.);
        assert!(guest.accept(packet.clone(), 8, now + Duration::from_millis(50)));
        let shown = observe(guest.render_frame(), 0.05);
        assert_eq!(ally.press, shown.press);
        assert_eq!(shown.spark, 0.);
        assert_eq!(
            postcard::to_stdvec(&packet).unwrap(),
            postcard::to_stdvec(&snapshot(&w, 2)).unwrap()
        );
        strike(&mut w, 8, 12.);
        w.simulation_tick += 2;
        assert!(guest.accept(snapshot(&w, 4), 8, now + Duration::from_millis(150)));
        assert_eq!(observe(guest.render_frame(), 0.15), Brace::default());
    }

    #[test]
    fn real_ticks_leave_wire_and_rng_identical_to_suppressed_mode() {
        let run = |headless| {
            let mut world = World::seeded(31793, headless);
            let mut state = PresentationState::default();
            state.set_suppressed(headless);
            world.bosses.boss_poison_timer[0] = 2.;
            world.bosses.boss_poison_dps[0] = 12.;
            let mut checkpoints = vec![];
            let mut seen = false;
            for tick in 0..48 {
                step_match_with_presentation(&mut state, &mut world, None, |_, _| {}).unwrap();
                let frame = state.authority_frame(&world);
                assert_eq!(frame.mob_hits.is_none(), headless);
                if !headless {
                    seen |= observe(frame, f64::from(tick) * 0.05).glow > 0.;
                }
                checkpoints.push((
                    world.simulation_rng_preview(),
                    postcard::to_stdvec(&WorldSnapshot::from_frame(
                        &world.replication_frame(),
                        tick,
                    ))
                    .unwrap(),
                ));
            }
            assert_eq!(seen, !headless);
            checkpoints
        };
        let a = run(false);
        let b = run(true);
        assert!(a == b);
    }
}
