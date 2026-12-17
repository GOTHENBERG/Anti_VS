//! N1: check V1 materialization and selection on the current authority/replication boundary.
use std::collections::HashSet;

use anti_vs_sim::{
    ecs::{
        components::combat::{DamageType, Faction},
        world::{AcidPoolEntity, ProjectileEntity, SoulGemEntity, World},
    },
    protocol::snapshot::{SnapshotBuilder, SnapshotDetail, WorldSnapshot},
};
use glam::{Vec2, vec2};

const ANCHOR: Vec2 = vec2(1000.0, 1000.0);
const GUEST: Vec2 = vec2(2400.0, 1000.0);
const LIMITS: [(SnapshotDetail, usize, usize, usize); 3] = [
    (SnapshotDetail::Full, 320, 350, 128),
    (SnapshotDetail::Reduced, 200, 125, 96),
    (SnapshotDetail::Low, 128, 64, 64),
];

fn scene() -> World {
    let mut w = World::seeded(202, true);
    w.bosses.boss_pos[0] = ANCHOR;
    assert!(w.add_coop_boss(7, GUEST, "second", 0));
    w
}

fn shot(id: usize, pos: Vec2) -> ProjectileEntity {
    ProjectileEntity {
        id,
        pos,
        prev_pos: pos - Vec2::X,
        vel: Vec2::ZERO,
        damage: 7.5,
        damage_type: DamageType::True,
        armor_penetration: 0.0,
        lifetime: 1.0,
        radius: 2.0,
        pierce: 1,
        faction: Faction::Boss,
        owner_boss_id: Some(1),
        source_weapon: None,
        homing_strength: 0.0,
    }
}

fn gem(id: usize, pos: Vec2, magnet: bool) -> SoulGemEntity {
    SoulGemEntity {
        id,
        pos,
        xp_value: 3.5,
        is_magnet: magnet,
    }
}

fn pool(dps: u32, pos: Vec2) -> AcidPoolEntity {
    AcidPoolEntity {
        id: 0, // The authority assigns the internal ID. V1 does not contain it.
        pos,
        radius: 17.0,
        lifetime: 0.75,
        dps: dps as f32,
        corrosive: dps % 2 == 0,
        is_director_source: dps % 2 == 1,
        owner_boss_id: Some(7),
    }
}

fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325_u64, |state, &b| {
        (state ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

fn wire(snapshot: &WorldSnapshot) -> Vec<u8> {
    let bytes = postcard::to_stdvec(snapshot).unwrap();
    let decoded = postcard::from_bytes::<WorldSnapshot>(&bytes).unwrap();
    assert_eq!(bytes, postcard::to_stdvec(&decoded).unwrap());
    bytes
}

#[test]
fn complete_budget_retains_source_order_and_wire_fields() {
    let mut w = scene();
    for (id, dist) in [(91, 500.0), (3, 20.0), (81, 100.0)] {
        let pos = ANCHOR + dist * Vec2::X;
        let mut projectile = shot(id, pos);
        projectile.vel = vec2(dist, -dist);
        w.projectiles.push(projectile);
        w.gems.push(gem(id, pos, id == 3));
        w.acid_pools.push(pool(id as u32, pos));
    }
    let frame = w.replication_frame();
    let mut builder = SnapshotBuilder::default();
    let mut out = WorldSnapshot::default();
    let empty = HashSet::new();
    let mut hashes = vec![];
    for (detail, _, _, _) in LIMITS {
        builder.build_into(&mut out, &frame, 1, detail, 2, &empty);
        assert_eq!(
            out.projectiles.iter().map(|r| r.id).collect::<Vec<_>>(),
            [91, 3, 81]
        );
        assert_eq!(
            out.gems.iter().map(|r| r.id).collect::<Vec<_>>(),
            [91, 3, 81]
        );
        assert_eq!(
            out.acid_pools
                .iter()
                .map(|r| r.dps as u32)
                .collect::<Vec<_>>(),
            [91, 3, 81]
        );
        assert_eq!(out.projectiles[1].damage, 7.5);
        assert_eq!(out.projectiles[1].radius, 2.0);
        assert_eq!(out.projectiles[1].lifetime, 1.0);
        assert!(out.gems[1].is_magnet);
        assert_eq!(out.gems[1].xp_value, 3.5);
        assert_eq!(out.acid_pools[1].radius, 17.0);
        assert_eq!(out.acid_pools[1].lifetime, 0.75);
        assert!(out.acid_pools[1].is_director_source);
        assert!(!out.acid_pools[1].corrosive);
        hashes.push(fingerprint(&wire(&out)));
    }
    assert_eq!(hashes, [0x9367226c3e76642b; 3]);
}

#[test]
fn capped_membership_uses_slot_ties_retention_and_imminent_threats() {
    let mut hashes = Vec::new();
    for (detail, p, g, a) in LIMITS {
        let mut w = scene();
        let east = |d: f32| ANCHOR + d * Vec2::X;
        for n in 0..p - 2 {
            w.projectiles.push(shot(10_000 - n, east(200.0)));
        }
        for (id, dist) in [(901, 250.0), (103, 250.0), (500, 260.0)] {
            w.projectiles.push(shot(id, east(dist)));
        }
        let mut threat = shot(999, east(600.0));
        threat.vel = vec2(-10_000.0, 0.0);
        threat.faction = Faction::Director;
        let mut expires = threat.clone();
        expires.id = 998;
        expires.lifetime = 0.001;
        w.projectiles.extend([threat, expires]);
        for n in 0..g - 2 {
            w.gems.push(gem(20_000 - n, east(100.0), false));
        }
        for (id, dist, special) in [
            (902, 150.0, false),
            (102, 150.0, false),
            (710, 699.0, true),
            (711, 701.0, true),
        ] {
            w.gems.push(gem(id, east(dist), special));
        }
        for n in 0..a - 1 {
            w.acid_pools.push(pool(1000 + n as u32, east(200.0)));
        }
        w.acid_pools.push(pool(901, east(250.0)));
        w.acid_pools.push(pool(101, east(250.0)));

        let frame = w.replication_frame();
        let mut out = WorldSnapshot::default();
        let mut builder = SnapshotBuilder::default();
        let empty = HashSet::new();
        builder.build_into(&mut out, &frame, 1, detail, 2, &empty);

        let projectile_ids =
            |s: &WorldSnapshot| s.projectiles.iter().map(|r| r.id).collect::<HashSet<_>>();
        let gem_ids = out.gems.iter().map(|r| r.id).collect::<HashSet<_>>();
        let acid_dps = out
            .acid_pools
            .iter()
            .map(|r| r.dps as u32)
            .collect::<HashSet<_>>();
        assert_eq!(out.projectiles.len(), p);
        assert_eq!(out.gems.len(), g);
        assert_eq!(out.acid_pools.len(), a);
        let mut expected: HashSet<u64> = (0..p as u64 - 2).map(|n| 10_000 - n).collect();
        expected.extend([901, 999]);
        assert_eq!(projectile_ids(&out), expected);
        let mut expected_gems: HashSet<u64> = (0..g as u64 - 2).map(|n| 20_000 - n).collect();
        expected_gems.extend([902, 710]);
        assert_eq!(gem_ids, expected_gems);
        let mut expected_acid: HashSet<u32> = (1000..1000 + a as u32 - 1).collect();
        expected_acid.insert(901);
        assert_eq!(acid_dps, expected_acid);
        let baseline = wire(&out);
        let cap = [
            out.projectiles.capacity(),
            out.gems.capacity(),
            out.acid_pools.capacity(),
        ];
        builder.build_into(&mut out, &frame, 1, detail, 2, &empty);
        assert_eq!(baseline, wire(&out));
        assert_eq!(
            cap,
            [
                out.projectiles.capacity(),
                out.gems.capacity(),
                out.acid_pools.capacity()
            ]
        );
        let sent = HashSet::from([500_u64]);
        builder.build_into(&mut out, &frame, 1, detail, 2, &sent);
        expected.remove(&901);
        expected.insert(500);
        assert_eq!(projectile_ids(&out), expected);
        let retained = wire(&out);

        // Another recipient reuses the same scratch but not the first player's focus/contact horizon.
        builder.build_into(&mut out, &frame, 7, detail, 2, &empty);
        assert!(projectile_ids(&out).contains(&998));
        let guest = wire(&out);
        builder.build_into(&mut out, &frame, 1, detail, 2, &empty);
        assert_eq!(baseline, wire(&out));
        hashes.push([
            fingerprint(&baseline),
            fingerprint(&retained),
            fingerprint(&guest),
        ]);
    }
    assert_eq!(
        hashes,
        [
            [0x955f2dced57e76bd, 0xf18ffb9c56f19129, 0x7705536f14828ba3],
            [0x1a2251c0458228b3, 0x5e451418efb0b7, 0xe2efc8a1e86bec40],
            [0x7adc1ca4b43c738, 0x7a4e41cf39d0f94c, 0xd1a633cf9da7a7f6]
        ]
    );
}
