use super::*;
use crate::{
    content::{
        mobs::cast_range,
        structures::{snap_to_build_grid, spawn_wall},
    },
    core::math::calculate_lead_direction,
    ecs::{
        systems::{
            boss_ai, coop, movement,
            skills::{update_enemy_mob_attacks, update_world_structures},
        },
        world::{MobEntity, World},
    },
};
use glam::vec2;

const DT: f32 = FIXED_SIM_DT;
const CASTERS: [(u8, f32, f32); 6] = [
    (3, 230., 2.),
    (7, 260., 2.2),
    (8, 280., 2.8),
    (11, 260., 1.6),
    (15, 300., 1.8),
    (16, 320., 2.4),
];

fn make_world() -> World {
    let mut w = World::seeded(31793, true);
    w.structures.clear();
    w.mobs.clear();
    w.bosses.boss_pos[0] = vec2(6000., 8000.);
    w
}

fn fire(w: &mut World) {
    update_enemy_mob_attacks(w, DT);
}

#[test]
fn open_space_preserves_direction_bits_range_and_cooldowns() {
    for (tier, speed, delay) in CASTERS {
        let mut w = make_world();
        let a = w.bosses.boss_pos[0];
        let v = vec2(140., -20.);
        let range = cast_range(tier).unwrap();
        w.bosses.boss_vel[0] = v;
        w.mobs
            .push(MobEntity::new_test(111, a + vec2(-40., 130.), tier));
        w.mobs
            .push(MobEntity::new_test(112, a + vec2(range, 0.), tier));
        let expected = calculate_lead_direction(w.mobs.row(0).pos, a, v, speed).unwrap() * speed;
        fire(&mut w);
        fire(&mut w);
        assert_eq!(w.projectiles.len(), 1);
        assert_eq!(w.projectiles.row(0).vel, expected);
        assert_eq!(w.mobs.row(0).attack_timer, delay);
        assert_eq!(w.mobs.row(1).attack_timer, 0.);
    }
}

#[test]
fn first_tick_pose_already_resolves_barricade_before_combat() {
    let mut w = make_world();
    let wall = snap_to_build_grid(w.bosses.boss_pos[0]);
    spawn_wall(&mut w, wall);
    let held = wall - 43. * Vec2::X;
    w.bosses.boss_pos[0] = held;
    boss_ai::update_player_boss(&mut w, 0, DT, Vec2::X, Vec2::X, false);
    assert_eq!(w.bosses.boss_pos[0], held + 8. * Vec2::X);
    assert_eq!(w.bosses.boss_vel[0], Vec2::X * 160.);
    for (n, (tier, _, _)) in CASTERS.iter().enumerate() {
        w.mobs
            .push(MobEntity::new_test(300 + n, held - Vec2::Y * 210., *tier));
    }
    let rng = w.simulation_rng_preview();
    fire(&mut w);
    assert_eq!(w.projectiles.len(), 6);
    for (z, (_, s, _)) in w.projectiles.iter().zip(CASTERS) {
        assert_eq!(z.vel, Vec2::Y * s);
    }
    assert_eq!(w.simulation_rng_preview(), rng);
    assert_eq!(w.bosses.boss_pos[0], held + 8. * Vec2::X);
    assert_eq!(w.bosses.boss_vel[0], Vec2::X * 160.);
    movement::update_movement(&mut w, DT);
    assert_eq!(w.bosses.boss_pos[0], held);
    assert_eq!(w.bosses.boss_vel[0], Vec2::ZERO);
}

#[test]
fn against_edges_corner_and_diagonal_held_input_matches_actual_tick_positions() {
    for (p, dir) in [
        (vec2(55., 500.), -Vec2::X),
        (vec2(MAP_WIDTH - 35., 500.), Vec2::X),
        (vec2(500., 35.), -Vec2::Y),
        (vec2(500., MAP_HEIGHT - 35.), Vec2::Y),
        (vec2(35., 35.), vec2(-1., -1.)),
        (vec2(35., 500.), vec2(-1., 1.)),
    ] {
        let mut w = make_world();
        w.bosses.boss_pos[0] = p;
        boss_ai::update_player_boss(&mut w, 0, DT, dir, Vec2::X, false);
        let a = w.bosses.boss_pos[0];
        let v = w.bosses.boss_vel[0];
        let path = WalkPreview::sample(a, v, &w.structures).unwrap();
        for (k, predicted) in path.points.iter().enumerate() {
            if k > 0 {
                boss_ai::update_player_boss(&mut w, 0, DT, dir, Vec2::X, false);
            }
            assert_eq!(w.bosses.boss_pos[0], *predicted);
        }
    }
}

#[test]
fn slide_and_expiry_match_authority_for_primary_and_guest() {
    for actor in [0, 1] {
        for (dir, expire) in [(vec2(1., 0.15), false), (Vec2::X, true)] {
            let mut w = make_world();
            let c = snap_to_build_grid(w.bosses.boss_pos[0]);
            spawn_wall(&mut w, c);
            if expire {
                w.structures.lifetime[0] = 0.16;
            }
            if actor == 1 {
                assert!(w.add_coop_boss(7, c, "second", 0));
            }
            w.bosses.boss_pos[actor] = c - Vec2::X * 43.;
            boss_ai::update_player_boss(&mut w, actor, DT, dir, Vec2::X, false);
            update_world_structures(&mut w, DT);
            let predicted = WalkPreview::sample(
                w.bosses.boss_pos[actor],
                w.bosses.boss_vel[actor],
                &w.structures,
            )
            .unwrap();
            for (k, point) in predicted.points.iter().enumerate() {
                if k > 0 {
                    boss_ai::update_player_boss(&mut w, actor, DT, dir, Vec2::X, false);
                    update_world_structures(&mut w, DT);
                }
                if actor == 0 {
                    movement::update_movement(&mut w, DT);
                } else {
                    coop::update_coop_boss_environment(&mut w, DT);
                }
                assert_eq!(w.bosses.boss_pos[actor], *point, "actor {actor} sample {k}");
            }
        }
    }
}

#[test]
fn assigned_nearest_and_fallen_player_do_not_share_paths() {
    let mut w = make_world();
    let pos = vec2(35., 500.);
    let near = pos + vec2(100., -160.);
    w.bosses.boss_pos[0] = near;
    assert!(w.add_coop_boss(7, pos, "other", 0));
    w.bosses.boss_vel[1] = -160. * Vec2::X;
    let source = pos - 150. * Vec2::Y;
    let mut m = MobEntity::new_test(88, source, 3);
    m.target_boss_id = Some(7);
    w.mobs.push(m);
    w.mobs.push(MobEntity::new_test(89, source, 3));
    fire(&mut w);
    let usual = (near - source).normalize_or_zero() * 230.;
    assert_eq!(w.projectiles.row(0).vel, 230. * Vec2::Y);
    assert_eq!(w.projectiles.row(1).vel, usual);
    w.bosses.boss_health[1].current = 0.;
    *w.mobs.row_mut(0).attack_timer = 0.;
    fire(&mut w);
    assert_eq!(w.projectiles.row(2).vel, usual);
}

#[test]
fn no_stale_movement_after_reversal_or_destroyed_wall() {
    let mut w = make_world();
    let c = snap_to_build_grid(w.bosses.boss_pos[0]);
    spawn_wall(&mut w, c);
    let p = c - Vec2::X * 43.;
    w.bosses.boss_pos[0] = p;
    let src = p - 160. * Vec2::Y;
    w.mobs.push(MobEntity::new_test(60, src, 3));
    for (index, vel) in [Vec2::X, -Vec2::X, Vec2::X].into_iter().enumerate() {
        if index == 2 {
            w.structures.health[0].current = 0.;
        }
        w.bosses.boss_vel[0] = vel * 160.;
        *w.mobs.row_mut(0).attack_timer = 0.;
        fire(&mut w);
        let expected = if index == 0 {
            Vec2::Y
        } else {
            calculate_lead_direction(src, p, vel * 160., 230.).unwrap()
        };
        assert_eq!(w.projectiles.row(index).vel, expected * 230.);
        assert_eq!(w.projectiles.row(0).vel, Vec2::Y * 230.);
    }
}

#[test]
fn irrelevant_edge_after_contact_and_noncasters_remain_untouched() {
    let mut w = make_world();
    let p = vec2(340., 510.);
    w.bosses.boss_pos[0] = p;
    let v = -160. * Vec2::X;
    w.bosses.boss_vel[0] = v;
    let source = p - Vec2::Y * 80.;
    assert!(WalkPreview::sample(p, v, &w.structures).is_some());
    for tier in 1..=18 {
        w.mobs
            .push(MobEntity::new_test(40 + tier as usize, source, tier));
    }
    fire(&mut w);
    assert_eq!(w.projectiles.len(), 6);
    for (z, (_, speed, _)) in w.projectiles.iter().zip(CASTERS) {
        assert_eq!(
            z.vel,
            calculate_lead_direction(source, p, v, speed).unwrap() * speed
        );
    }
}

#[test]
fn many_walls_and_push_out_of_band_use_full_live_order() {
    for count in [4, 26] {
        let mut w = make_world();
        let initial = w.bosses.boss_pos[0];
        for k in 0..count {
            let p = initial + vec2(k as f32 * 41. - 2., 0.);
            spawn_wall(&mut w, p);
            w.structures.pos[k] = if count > 24 && k < 24 {
                initial + vec2(0., 60.)
            } else if count > 24 {
                initial + vec2(-3., 0.)
            } else {
                p
            };
        }
        let path = WalkPreview::sample(initial, Vec2::ZERO, &w.structures).unwrap();
        movement::update_movement(&mut w, DT);
        assert_eq!(path.points[0], w.bosses.boss_pos[0]);
        if count == 4 {
            assert_eq!(path.points[0].x, initial.x + 164.);
        }
    }
}

#[test]
fn wall_projection_ignores_dead_and_non_wall_columns_without_reordering_living_walls() {
    let mut clean = make_world();
    let mut decorated = make_world();
    let origin = clean.bosses.boss_pos[0];
    let ignored = origin + vec2(12.0, -3.0);
    spawn_wall(&mut decorated, ignored);
    decorated.structures.pos[0] = ignored;
    decorated.structures.health[0].current = 0.0;

    // Overlapping survivors keep their relative slot order; interleave a living
    // non-wall with geometry that would push the player if type were ignored.
    for (i, delta) in [vec2(41.0, 0.0), vec2(83.0, 0.0)].into_iter().enumerate() {
        for world in [&mut clean, &mut decorated] {
            spawn_wall(world, origin + delta);
            let last = world.structures.len() - 1;
            world.structures.pos[last] = origin + delta;
        }
        if i == 0 {
            spawn_wall(&mut decorated, ignored);
            let last = decorated.structures.len() - 1;
            decorated.structures.pos[last] = ignored;
            decorated.structures.structure_type[last] = crate::content::structures::STRUCTURE_OBELISK;
        }
    }

    let intent = Vec2::X * 160.0;
    let clean_path = WalkPreview::sample(origin, intent, &clean.structures).unwrap();
    let decorated_path = WalkPreview::sample(origin, intent, &decorated.structures).unwrap();
    assert_eq!(clean_path.points, decorated_path.points);
    let rng = decorated.simulation_rng_preview();
    movement::update_movement(&mut clean, DT);
    movement::update_movement(&mut decorated, DT);
    assert_eq!(decorated.bosses.boss_pos[0], clean.bosses.boss_pos[0]);
    assert_eq!(decorated.bosses.boss_vel[0], clean.bosses.boss_vel[0]);
    assert_eq!(decorated.simulation_rng_preview(), rng);
}
