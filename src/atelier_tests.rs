//! Producer tests: exercise match rules rather than injecting AudioEvent keys.
use super::*;
use crate::authority::execute_command_with_presentation as command;
use crate::content::{mobs::spawn_single_mob_at_pos, structures::*, weapons::*};
use crate::ecs::{
    components::{
        combat::{DamageType, Faction},
        inventory::{PassiveSlot, PassiveType, PerkChoice, WeaponType as W},
    },
    systems::{boss_ai, combat, coop, meditation, skills},
    world::{MobEntity, ProjectileEntity, SoulGemEntity, World},
};
use crate::protocol::commands::Command;
use AudioEvent::*;

#[derive(Default)]
struct Listen(Vec<AudioEvent>);
impl PresentationSink for Listen {
    fn enabled(&self) -> bool {
        true
    }
    fn emit(&mut self, event: PresentationEvent<'_>) {
        if let PresentationEvent::Audio(a) = event {
            self.0.push(a);
        }
    }
}
impl Listen {
    fn got(&self, event: AudioEvent) {
        assert!(self.0.contains(&event), "{event:?} absent: {:?}", self.0);
    }
}

fn scene() -> World {
    let mut w = World::seeded(217, true);
    w.bosses.boss_pos[0] = Vec2::splat(1000.);
    w.bosses.boss_inventory[0].weapons.clear();
    w.bosses.boss_inventory[0].astral_cloak_charges = 0;
    w
}

fn cast(
    kind: W,
    target: bool,
    full: bool,
    output: &mut dyn PresentationSink,
) -> (u32, usize, usize) {
    let mut w = scene();
    let p = w.bosses.boss_pos[0];
    w.bosses.boss_inventory[0]
        .weapons
        .push(get_weapon_def(kind).initial_slot());
    if full {
        w.bosses.boss_inventory[0].astral_cloak_charges = 4;
    }
    if target {
        w.mobs.push(MobEntity::new_test(10, p + Vec2::X * 62., 1));
        w.rebuild_spatial_grid();
    }
    w.run_authoritative(|w| {
        skills::update_skills_with_presentation(output, w, 0, 0.05);
        if matches!(
            kind,
            W::BladeSquall
                | W::HolyHammer
                | W::LightBastion
                | W::AegisOrbiters
                | W::InvincibleBastion
                | W::SacredScriptures
                | W::InfernalLiturgy
        ) {
            combat::update_combat_with_presentation(output, w, 0.05);
        }
    });
    (
        w.simulation_rng_preview(),
        w.projectiles.len(),
        w.acid_pools.len(),
    )
}

#[test]
fn all_56_forms_emit_one_exact_identity_with_rng_parity() {
    let mut unique = std::collections::HashSet::new();
    for form in EVOLUTION_RECIPES
        .into_iter()
        .flat_map(|r| [r.base, r.evolved])
    {
        let mut out = Listen::default();
        let a = cast(form, true, false, &mut out);
        assert_eq!(a, cast(form, true, false, &mut NoPresentation));
        assert_eq!(out.0, [AudioEvent::weapon(form)], "{form:?}");
        assert!(unique.insert(out.0[0]));
    }
    assert_eq!(unique.len(), 56);
    for form in [
        W::ArcaneScepter,
        W::BladeSquall,
        W::HolyHammer,
        W::LightBastion,
        W::AegisOrbiters,
        W::InvincibleBastion,
        W::SacredScriptures,
        W::InfernalLiturgy,
        W::AstralCloak,
        W::BloodEmperorShroud,
    ] {
        let mut out = Listen::default();
        cast(form, false, true, &mut out);
        assert!(out.0.is_empty(), "{form:?}: {:?}", out.0);
    }
}

fn funded() -> World {
    let mut w = scene();
    let d = w.directors.first_mut().unwrap();
    *d.points = 100_000.;
    *d.total_points_spent = 200_000.;
    *d.hero_cooldown = 0.;
    w
}

#[test]
fn director_paths_only_confirm_committed_spending() {
    let mut unique = std::collections::HashSet::new();
    let director_id = 1;
    for tier in 1..=18 {
        for max in [false, true] {
            let mut w = funded();
            let mut out = Listen::default();
            let cmd = if max {
                Command::SpawnSquadMax { director_id, tier }
            } else {
                Command::SpawnSquad { director_id, tier }
            };
            command(&mut out, &mut w, cmd.clone());
            assert!(!w.mobs.is_empty());
            assert_eq!(out.0, [AudioEvent::call(tier)]);
            unique.insert(out.0[0]);
            *w.directors.first_mut().unwrap().points = 0.;
            out.0.clear();
            command(&mut out, &mut w, cmd);
            assert!(out.0.is_empty());
        }
    }
    for tier in 0..=16 {
        let mut w = funded();
        let mut out = Listen::default();
        let structure_type = if tier == 0 {
            STRUCTURE_WALL
        } else {
            structure_type_for_altar_tier(tier)
        };
        let cmd = Command::PlaceStructure {
            director_id,
            structure_type,
            pos: Vec2::splat(1450.).into(),
        };
        command(&mut out, &mut w, cmd.clone());
        assert_eq!(w.structures.len(), 1);
        assert_eq!(
            out.0,
            [if tier == 0 {
                Wall
            } else {
                AudioEvent::build(tier)
            }]
        );
        unique.insert(out.0[0]);
        command(&mut out, &mut w, cmd);
        assert_eq!(out.0.len(), 1);
    }
    for grade_type in 0..3 {
        for max in [false, true] {
            let mut w = funded();
            let mut out = Listen::default();
            let cmd = if max {
                Command::UpgradeDirectorGradeMax {
                    director_id,
                    grade_type,
                }
            } else {
                Command::UpgradeDirectorGrade {
                    director_id,
                    grade_type,
                }
            };
            command(&mut out, &mut w, cmd);
            assert_eq!(out.0, [AudioEvent::grade(grade_type)]);
            unique.insert(out.0[0]);
        }
    }
    assert_eq!(unique.len(), 38);
}

#[test]
fn volleys_are_grouped_and_13_is_not_kamikaze_05() {
    for (tier, key) in [
        (3, Volley03),
        (7, Volley07),
        (8, Volley08),
        (11, Volley11),
        (15, Volley15),
        (16, Volley16),
    ] {
        let mut w = scene();
        let mut out = Listen::default();
        let p = w.bosses.boss_pos[0] + Vec2::X * 100.;
        for i in 0..48 {
            w.mobs.push(MobEntity::new_test(10 + i, p, tier));
        }
        for _ in 0..2 {
            skills::update_enemy_mob_attacks_with_presentation(&mut out, &mut w, 0.05);
        }
        assert_eq!(out.0, [key]);
        assert_eq!(w.projectiles.len(), 48);
    }
    for tier in [5, 13] {
        let mut w = scene();
        let mut out = Listen::default();
        w.run_authoritative(|w| {
            spawn_single_mob_at_pos(w, tier, w.bosses.boss_pos[0]);
            combat::update_combat_with_presentation(&mut out, w, 0.05);
        });
        assert_eq!(out.0.contains(&Kamikaze05), tier == 5);
    }
}

#[test]
fn real_hero_actions_clone_lifecycle_and_hole_edges() {
    for tier in [17, 18] {
        let mut w = scene();
        let mut out = Listen::default();
        let pos = w.bosses.boss_pos[0] + Vec2::X * 100.;
        w.run_authoritative(|w| {
            spawn_single_mob_at_pos(w, tier, pos);
            skills::update_heroes_and_clones_with_presentation(&mut out, w, 0.05);
        });
        if tier == 17 {
            for e in [HoleWarn, Twins, Nova] {
                out.got(e);
            }
            assert!(!out.0.contains(&Absorb));
            assert_eq!(w.mobs.len(), 3);
            assert!(w.mobs.row(1).has_duplicated);
            assert!(!w.black_holes.iter().next().unwrap().is_active);
            for _ in 0..26 {
                skills::update_black_holes_with_presentation(&mut out, &mut w, 0.05);
            }
            assert_eq!(out.0.iter().filter(|&&e| e == HoleLive).count(), 1);
            w.gems.push(SoulGemEntity {
                id: 3000,
                pos,
                xp_value: 3.,
                is_magnet: false,
            });
            w.mobs.row_mut(0).hero_skill_timers[2] = 0.;
            for _ in 0..6 {
                w.mobs.row_mut(1).hero_skill_timers[0] = 0.;
                w.run_authoritative(|w| {
                    skills::update_heroes_and_clones_with_presentation(&mut out, w, 0.05)
                });
            }
            out.got(Absorb);
            out.got(Echo);
            assert_eq!(w.mobs.len(), 3);
        } else {
            for e in [Magma, Cage, BurningShell, Meteor] {
                out.got(e);
            }
            assert_eq!(w.structures.len(), 6);
        }
        *w.mobs.row_mut(0).hero_enrage_timer = 0.02;
        for _ in 0..2 {
            w.run_authoritative(|w| {
                skills::update_heroes_and_clones_with_presentation(&mut out, w, 0.05)
            });
        }
        assert_eq!(out.0.iter().filter(|&&e| e == HeroRage).count(), 1);
    }
}

#[test]
fn meditation_spores_link_revive_and_evolution_are_edges() {
    let mut w = scene();
    let mut fx = Listen::default();
    w.bosses.boss_inventory[0].passives.push(PassiveSlot {
        kind: PassiveType::SporeMushroom,
        level: 1,
    });
    for _ in 0..35 {
        meditation::update_meditation_with_presentation(&mut fx, &mut w, 0, 0.05);
    }
    w.bosses.boss_vel[0] = Vec2::X * 100.;
    meditation::update_meditation_with_presentation(&mut fx, &mut w, 0, 0.05);
    assert_eq!(fx.0, [Spores, Meditation, MeditationEnd]);
    w.bosses.boss_inventory[0]
        .weapons
        .push(get_weapon_def(W::WindBlade).initial_slot());
    boss_ai::apply_perk_choice_with_presentation(
        &mut fx,
        &mut w,
        0,
        PerkChoice::EvolveWeapon {
            from: W::WindBlade,
            to: W::BladeSquall,
        },
    );
    fx.got(Evolve);
    assert!(!fx.0.contains(&BossLevelUp));
    let pos = w.bosses.boss_pos[0];
    w.add_coop_boss(7, pos + Vec2::X * 40., "friend", 0);
    w.mobs.push(MobEntity::new_test(55, pos + Vec2::X * 20., 1));
    coop::update_soul_link_with_presentation(&mut fx, &mut w, 0.05);
    fx.got(LinkContact);
    w.bosses.boss_health[1].current = 0.;
    fx.0.clear();
    coop::update_revives_with_presentation(&mut fx, &mut w, 0.05);
    w.bosses.boss_pos[1] = pos + Vec2::X * 90.;
    coop::update_revives_with_presentation(&mut fx, &mut w, 0.05);
    w.bosses.boss_pos[1] = pos + Vec2::X * 35.;
    for _ in 0..130 {
        coop::update_revives_with_presentation(&mut fx, &mut w, 0.05);
    }
    assert_eq!(fx.0, [ReviveStart, ReviveBreak, ReviveStart, ReviveDone]);
}

fn projectile(faction: Faction) -> ProjectileEntity {
    ProjectileEntity {
        id: 800,
        pos: Vec2::new(1140., 1000.),
        prev_pos: Vec2::new(960., 1000.),
        vel: Vec2::X * 3600.,
        damage: 25.,
        damage_type: DamageType::True,
        armor_penetration: 0.,
        lifetime: 0.05,
        radius: 1.,
        pierce: 1,
        faction,
        owner_boss_id: (faction == Faction::Boss).then_some(1),
        source_weapon: Some(W::ChainLightning),
        homing_strength: 0.,
    }
}

#[test]
fn chain_needs_a_second_target_and_barrier_is_not_a_parry() {
    for jump in [false, true] {
        let mut w = scene();
        let mut fx = Listen::default();
        w.bosses.boss_pos[0] = Vec2::splat(300.);
        w.bosses.boss_inventory[0].passives.push(PassiveSlot {
            kind: PassiveType::CalamityMortar,
            level: 1,
        });
        w.mobs.push(MobEntity::new_test(10, Vec2::splat(1000.), 1));
        if jump {
            w.mobs
                .push(MobEntity::new_test(11, Vec2::new(1070., 1000.), 1));
        }
        w.projectiles.push(projectile(Faction::Boss));
        w.run_authoritative(|w| combat::update_combat_with_presentation(&mut fx, w, 0.05));
        fx.got(Mortar);
        assert_eq!(fx.0.contains(&ChainJump), jump);
    }
    for parry in [false, true] {
        let mut w = scene();
        let mut fx = Listen::default();
        w.bosses.boss_inventory[0].astral_cloak_charges = 1;
        if parry {
            w.bosses.boss_inventory[0]
                .weapons
                .push(get_weapon_def(W::AegisOrbiters).initial_slot());
        }
        w.projectiles.push(projectile(Faction::Director));
        w.run_authoritative(|w| combat::update_combat_with_presentation(&mut fx, w, 0.05));
        assert_eq!(fx.0, [if parry { Parry } else { Barrier }]);
    }
}

#[test]
fn real_passive_and_structure_events_have_separate_outcomes() {
    let mut w = scene();
    let mut fx = Listen::default();
    w.bosses.boss_inventory[0].passives.extend([
        PassiveSlot {
            kind: PassiveType::RevivalPhylactery,
            level: 1,
        },
        PassiveSlot {
            kind: PassiveType::SoulHarvester,
            level: 1,
        },
    ]);
    w.bosses.boss_inventory[0]
        .weapons
        .push(get_weapon_def(W::NetherBlaze).initial_slot());
    for j in 0..120 {
        let mut m = MobEntity::new_test(j + 500, Vec2::splat(1500.), 1);
        m.health.current = 0.;
        m.last_hit_boss_id = Some(1);
        m.status.burn_timer = 2.;
        w.mobs.push(m);
    }
    w.run_authoritative(|w| combat::update_combat_with_presentation(&mut fx, w, 0.05));
    fx.got(HarvestSoul);
    fx.got(Ember);
    w.bosses.boss_health[0].current = 0.;
    w.run_authoritative(|w| combat::update_combat_with_presentation(&mut fx, w, 0.05));
    fx.got(Phylactery);
    let mut w = scene();
    spawn_blood_altar(&mut w, Vec2::splat(1550.));
    let st = w.structures.iter_mut().next().unwrap();
    *st.spawn_timer = 100.;
    *st.pulse_timer = 100.;
    w.run_authoritative(|w| skills::update_world_structures_with_presentation(&mut fx, w, 0.05));
    fx.got(AltarMend);
    fx.got(AltarWave);
    w.structures.iter_mut().next().unwrap().health.current = 0.;
    w.run_authoritative(|w| combat::update_combat_with_presentation(&mut fx, w, 0.05));
    fx.got(AltarBreak);
    for won in [false, true] {
        let mut w = scene();
        spawn_corner_obelisks(&mut w);
        w.obelisk_cycle_timer = 0.01;
        w.run_authoritative(|w| {
            skills::update_world_structures_with_presentation(&mut fx, w, 0.05)
        });
        fx.got(ObeliskActivate);
        let st = w.structures.iter_mut().find(|s| *s.is_active).unwrap();
        if won {
            st.health.current = 0.;
        } else {
            *st.state_timer = 0.;
        }
        w.run_authoritative(|w| {
            if won {
                combat::update_combat_with_presentation(&mut fx, w, 0.05);
            } else {
                skills::update_world_structures_with_presentation(&mut fx, w, 0.05);
            }
        });
        fx.got(if won { RiftClose } else { RiftBreach });
    }
}
