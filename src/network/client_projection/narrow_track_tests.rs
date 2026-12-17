use super::*;
use crate::{
    ecs::world::World,
    network::snapshot_v1 as wire,
};
use std::time::Duration;

fn bits(pos: Vec2) -> [u32; 2] { pos.to_array().map(f32::to_bits) }

fn guest_fixture() -> (WorldSnapshot, wire::Mob) {
    let mut host = World::seeded(202, true);
    host.bosses.boss_pos[0] = Vec2::new(840.0, 710.0);
    assert!(host.add_coop_boss(2, Vec2::new(880.0, 720.0), "guest", 0));
    host.mobs.push(MobEntity::new_test(501, Vec2::new(800.0, 700.0), 1));
    host.rebuild_spatial_grid();
    let sample = WorldSnapshot::from_frame(&host.replication_frame(), 10);
    let mob = sample.mobs[0].clone();
    (sample, mob)
}

fn mob_at(prototype: &wire::Mob, id: u64, pos: Vec2) -> wire::Mob {
    wire::Mob { id, pos: pos.into(), ..prototype.clone() }
}

fn shot(id: u64, pos: Vec2, phase: usize) -> wire::Projectile {
    wire::Projectile {
        id,
        pos: pos.into(),
        vel: Vec2::new(120.0 + (id % 8) as f32, 10.0 + phase as f32).into(),
        damage: 4.0 + (id % 7) as f32,
        damage_type: wire::DamageType::Physical,
        radius: 5.0 + (id % 3) as f32,
        faction: wire::Faction::Boss,
        source_weapon: None,
        lifetime: 2.0 - phase as f32 * 0.125,
    }
}

fn verify_ids_and_grid(view: &ClientProjection, mob_ids: &[usize], shot_ids: &[usize]) {
    assert_eq!(view.mobs.ids(), mob_ids);
    assert_eq!(&view.projectiles.id[..], shot_ids);
    assert_eq!(view.mob_tracks.current.iter().map(|(id, _)| *id).collect::<Vec<_>>(), mob_ids);
    assert_eq!(view.projectile_tracks.current.iter().map(|(id, _)| *id).collect::<Vec<_>>(), shot_ids);
    assert!(view.spatial_grid.covers_slice(view.mobs.positions(), |&pos| pos));
}

#[test]
fn full_interest_tracks_match_host_ids_despite_reorder_and_frame_poll() {
    let (mut first, template) = guest_fixture();
    first.simulation_tick = 20;
    let mob_pos = |slot: usize| Vec2::new(700.0 + (slot % 40) as f32 * 7.0,
                                          600.0 + (slot / 40) as f32 * 11.0);
    let shot_pos = |slot: usize| Vec2::new(720.0 + (slot % 32) as f32 * 6.0,
                                           630.0 + (slot / 32) as f32 * 13.0);
    first.mobs = (0..600).map(|i| mob_at(&template, 1000 + i as u64, mob_pos(i))).collect();
    first.projectiles = (0..320).map(|i| shot(5000 + i as u64, shot_pos(i), 0)).collect();
    let start = Instant::now();
    let mut view = ClientProjection::default();
    assert!(view.accept(first.clone(), 2, start));
    assert_eq!(view.bosses.id[0], 2, "camera follows the actual guest");
    assert_eq!(view.mobs.len(), 600);
    assert_eq!(view.projectiles.len(), 320);

    let mut second = first;
    second.sequence += 1;
    second.simulation_tick += 2;
    let mut ms: Vec<_> = (0..600usize).collect();
    ms.rotate_left(137);
    let ps: Vec<_> = (0..320usize).rev().collect();
    let mob_delta = Vec2::new(48.0, -12.0);
    let shot_delta = Vec2::new(72.0, 20.0);
    second.mobs = ms.iter().map(|&i| mob_at(&template, 1000 + i as u64, mob_pos(i) + mob_delta)).collect();
    second.projectiles = ps.iter().map(|&i| shot(5000 + i as u64, shot_pos(i) + shot_delta, 1)).collect();
    let received = start + Duration::from_millis(100);
    assert!(view.accept(second, 2, received));
    let expected_mob_ids: Vec<_> = ms.iter().map(|n| 1000 + n).collect();
    let expected_shot_ids: Vec<_> = ps.iter().map(|n| 5000 + n).collect();

    // The latest columns other than presentation position must not be written during polling.
    let other_columns = |p: &ClientProjection| p.projectiles.iter().map(|row| (
        row.id, bits(row.prev_pos), bits(row.vel), row.lifetime.to_bits(),
        row.radius.to_bits(), row.damage.to_bits(), row.pierce,
    )).collect::<Vec<_>>();
    let latest_other_columns = other_columns(&view);
    for (ms_after, progress) in [(0, 0.0), (25, 0.25), (50, 0.5), (75, 0.75), (100, 1.0), (150, 1.0)] {
        view.advance(received + Duration::from_millis(ms_after));
        verify_ids_and_grid(&view, &expected_mob_ids, &expected_shot_ids);
        for (&i, &pos) in ms.iter().zip(view.mobs.positions()) {
            let source = mob_pos(i);
            assert_eq!(bits(pos), bits(source.lerp(source + mob_delta, progress)));
        }
        for (&i, &pos) in ps.iter().zip(view.projectiles.pos.iter()) {
            let source = shot_pos(i);
            assert_eq!(bits(pos), bits(source.lerp(source + shot_delta, progress)));
        }
        assert_eq!(other_columns(&view), latest_other_columns, "poll must mutate pos only");
    }
}

#[test]
fn missing_id_reenters_without_old_segment_while_neighbor_keeps_interpolating() {
    let (template_snapshot, template_mob) = guest_fixture();
    let at_pos = |x| Vec2::new(x, 700.0);
    let sample = |seq, tick, mobs: &[(u64, f32)], shots: &[(u64, f32)]| {
        let mut s = template_snapshot.clone();
        s.sequence = seq;
        s.simulation_tick = tick;
        s.mobs = mobs.iter().map(|&(id, x)| mob_at(&template_mob, id, at_pos(x))).collect();
        s.projectiles = shots.iter().map(|&(id, x)| shot(id, at_pos(x + 20.0), 0)).collect();
        s
    };
    let t0 = Instant::now();
    let at = |ms| t0 + Duration::from_millis(ms);
    let mut view = ClientProjection::default();
    assert!(view.accept(sample(10, 20, &[(101, 500.0), (102, 700.0)],
                                     &[(201, 600.0), (202, 900.0)]), 2, at(0)));
    assert!(view.accept(sample(11, 22, &[(102, 730.0)], &[(202, 930.0)]), 2, at(100)));
    view.advance(at(150));
    verify_ids_and_grid(&view, &[102], &[202]);
    assert_eq!(view.mobs.positions(), &[at_pos(715.0)]);
    assert_eq!(&view.projectiles.pos[..], &[at_pos(935.0)]);

    assert!(view.accept(sample(12, 24, &[(101, 520.0), (102, 760.0)],
                                     &[(202, 960.0), (201, 620.0)]), 2, at(200)));
    // Reappearing IDs snap even though the new endpoint is near the old one.
    // The neighboring continuous IDs still start at their last endpoint, not
    // the last render sample of the preceding segment.
    verify_ids_and_grid(&view, &[101, 102], &[202, 201]);
    assert_eq!(view.mobs.positions(), &[at_pos(520.0), at_pos(730.0)]);
    assert_eq!(&view.projectiles.pos[..], &[at_pos(950.0), at_pos(640.0)]);
    view.advance(at(250));
    assert_eq!(view.mobs.positions(), &[at_pos(520.0), at_pos(745.0)]);
    assert_eq!(&view.projectiles.pos[..], &[at_pos(965.0), at_pos(640.0)]);

    // The unchanged wire rules treat a skipped snapshot as an interest break.
    assert!(view.accept(sample(14, 26, &[(102, 780.0), (101, 550.0)],
                                     &[(201, 650.0), (202, 980.0)]), 2, at(300)));
    verify_ids_and_grid(&view, &[102, 101], &[201, 202]);
    assert_eq!(view.mobs.positions(), &[at_pos(780.0), at_pos(550.0)]);
    assert_eq!(&view.projectiles.pos[..], &[at_pos(670.0), at_pos(1000.0)]);
    view.advance(at(375));
    assert_eq!(view.mobs.positions(), &[at_pos(780.0), at_pos(550.0)]);
    assert_eq!(&view.projectiles.pos[..], &[at_pos(670.0), at_pos(1000.0)]);
}
