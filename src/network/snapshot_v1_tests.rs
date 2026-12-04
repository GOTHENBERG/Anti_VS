use super::snapshot_v1::*;
use crate::network::snapshot_codec::{SnapshotDecoder, SnapshotEncoder, SnapshotError};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use std::io::{Read, Write};

// Independent postcard fixture. Keep these bytes fixed for the lifetime of V1.
// Freezing the uncompressed body lets zlib change its compression strategy.
fn fixture() -> Vec<u8> {
    let mut bytes = vec![7, 42]; // sequence, tick
    let floats = |bytes: &mut Vec<u8>, values: &[f32]| {
        for value in values {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    };
    floats(&mut bytes, &[2.1, 60.0]);
    bytes.extend([0, 0, 1, 2]); // running, no pause initiator, one boss, id 2
    floats(&mut bytes, &[10., 20., 1., 0., 0., 1.]);
    bytes.extend([1, b'B', 3]); // name and skin
    floats(&mut bytes, &[80., 100., 4., 0.1, 0.2, 0.3, 0.4, 0.5]); // HP, resists
    bytes.extend([1, 20, 8]); // one BladeSquall, level 8
    floats(&mut bytes, &[0.25, 1.5, 77.]);
    bytes.extend([1, 4, 2, 1, 12, 5, 9]); // evolved, limit break, shots, one passive, kind/level, boss level
    floats(&mut bytes, &[11., 90.]);
    bytes.extend([1, 1, b'P']); // last chosen perk
    floats(&mut bytes, &[1.25]);
    bytes.push(2); // cloak charges
    floats(&mut bytes, &[0., 0., 0., 0., 0., 0.5, 0.75, 1., 2.]);
    bytes.extend([2, 1, 1, 3]); // pending levels, relics, Some(three choices)
    bytes.extend([0, 2, 2, 0, 20, 5, 0, 1, b'W']); // upgrade, evolution, limit break
    bytes.extend([0xac, 0x02, 0]); // offer id 300, no death ray
    bytes.extend([0; 8]); // director and seven empty entity/effect lists
    floats(&mut bytes, &[0.25]);
    bytes
}

fn packet(body: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(b"AVSS\x00\x01".to_vec(), Compression::fast());
    encoder.write_all(body).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn frozen_v1_preserves_hud_equipment_and_offer_order() {
    let body = fixture();
    let snapshot = SnapshotDecoder::default()
        .decode_v1(&packet(&body))
        .unwrap();
    assert_eq!((snapshot.sequence, snapshot.simulation_tick), (7, 42));
    let boss = &snapshot.bosses[0];
    assert_eq!(
        (
            boss.name.as_str(),
            boss.skin,
            boss.health.current,
            boss.dash_cooldown
        ),
        ("B", 3, 80., 0.75)
    );
    let inv = &boss.inventory;
    assert_eq!(
        (inv.level, inv.current_xp, inv.xp_to_next_level),
        (9, 11., 90.)
    );
    assert_eq!(
        (
            inv.last_chosen_perk.as_deref(),
            inv.perk_announcement_timer,
            inv.astral_cloak_charges
        ),
        (Some("P"), 1.25, 2)
    );
    assert_eq!(
        inv.weapons,
        [WeaponSlot {
            kind: WeaponId::BladeSquall,
            level: 8,
            cooldown_timer: 0.25,
            base_cooldown: 1.5,
            damage: 77.,
            is_evolved: true,
            limit_break_level: 4,
            bonus_projectiles: 2,
        }]
    );
    assert_eq!(
        inv.passives,
        [PassiveSlot {
            kind: PassiveId::PrismaticFocus,
            level: 5
        }]
    );
    assert_eq!(
        (
            boss.pending_level_ups,
            boss.pending_relic_choices,
            boss.perk_offer_id
        ),
        (2, 1, 300)
    );
    assert_eq!(
        boss.level_up_options.as_deref().unwrap(),
        [
            PerkChoice::UpgradeWeapon(WeaponId::ArcaneScepter),
            PerkChoice::EvolveWeapon {
                from: WeaponId::WindBlade,
                to: WeaponId::BladeSquall
            },
            PerkChoice::LimitBreakProjectiles {
                weapon_idx: 0,
                name: "W".into()
            },
        ]
    );
    let mut encoder = SnapshotEncoder::default();
    let encoded = encoder.encode(&snapshot).unwrap();
    assert_eq!(&encoded[..6], b"AVSS\x00\x01");
    let mut actual = Vec::new();
    ZlibDecoder::new(&encoded[6..])
        .read_to_end(&mut actual)
        .unwrap();
    assert_eq!(actual, body);
}

#[test]
fn refuses_unknown_schema_before_inflation_and_recovers_on_next_packet() {
    let mut decoder = SnapshotDecoder::default();
    assert_eq!(
        decoder.decode_v1(b"AVSS\x00\x02").unwrap_err(),
        SnapshotError::UnsupportedVersion(2)
    );
    let valid = packet(&fixture());
    for invalid in [&valid[..5], &valid[6..], &valid[..valid.len() - 1]] {
        assert_eq!(
            decoder.decode_v1(invalid).unwrap_err(),
            SnapshotError::Malformed
        );
    }
    let mut body = fixture();
    body.push(0);
    assert_eq!(
        decoder.decode_v1(&packet(&body)).unwrap_err(),
        SnapshotError::Malformed
    );
    assert_eq!(decoder.decode_v1(&valid).unwrap().simulation_tick, 42);
}

#[test]
fn validates_id_namespaces_and_numeric_boundaries() {
    use crate::ecs::world::World as GameWorld;
    use crate::network::snapshot::WorldSnapshot;
    use macroquad::prelude::Vec2;

    let mut game = GameWorld::new();
    game.mobs
        .push(crate::ecs::world::MobEntity::new_test(1, Vec2::ZERO, 18));
    crate::content::structures::spawn_corner_obelisks(&mut game);
    let mut valid = WorldSnapshot::from_frame(&game.replication_frame(), 7);
    valid.bosses[0].id = 8;
    valid.bosses[0].skin = 4;
    valid.bosses[0].health.current = 0.0;
    valid.bosses[0].name = "Я".repeat(32);
    valid.mobs[0].target_boss_id = Some(1); // Slot references need not resolve in the snapshot.
    valid.mobs[0].radius = 0.0;
    valid.mobs[0].status.slow_factor = 1.0;
    valid.projectiles.push(Projectile {
        id: 1,
        pos: Vec2::ZERO.into(),
        vel: Vec2::X.into(),
        damage: 0.0,
        damage_type: DamageType::Physical,
        radius: 1.0,
        faction: Faction::Boss,
        source_weapon: None,
        lifetime: 1.0,
    });
    valid.gems.push(Gem {
        id: 1,
        pos: game.bosses[0].boss_pos.into(),
        xp_value: 0.0,
        is_magnet: true,
    });
    valid.black_holes.push(BlackHole {
        id: 1,
        owner_id: 404,
        center_pos: Vec2::ZERO.into(),
        radius: 40.0,
        orbit_angle: -1.0,
        orbit_dist: 80.0,
        orbit_speed: -1.0,
        duration: 3.0,
        is_active: true,
        spin_angle: 0.0,
    });
    valid.soul_link_tension = 2.0;
    let mut decoder = SnapshotDecoder::default();
    let mut encoder = SnapshotEncoder::default();
    assert!(decoder.decode_v1(encoder.encode(&valid).unwrap()).is_ok());

    let edits: &[fn(&mut World)] = &[
        |s| s.bosses.push(s.bosses[0].clone()),
        |s| s.bosses[0].id = 9,
        |s| s.bosses[0].skin = 5,
        |s| s.bosses[0].health.current = -0.01,
        |s| s.bosses[0].inventory.weapons[0].cooldown_timer = f32::NAN,
        |s| s.bosses[0].inventory.weapons[0].level = 9,
        |s| {
            s.bosses[0].level_up_options = Some(vec![PerkChoice::LimitBreakDamage {
                weapon_idx: 1,
                name: "W".into(),
            }])
        },
        |s| s.mobs.push(s.mobs[0].clone()),
        |s| s.mobs[0].status.slow_factor = 1.01,
        |s| s.mobs[0].tier = 19,
        |s| s.mobs[0].radius = -0.01,
        |s| s.projectiles.push(s.projectiles[0].clone()),
        |s| s.projectiles[0].vel.x = f32::MAX,
        |s| s.gems.push(s.gems[0].clone()),
        |s| s.gems[0].id = 0,
        |s| s.structures.push(s.structures[0].clone()),
        |s| s.black_holes.push(s.black_holes[0].clone()),
        |s| s.black_holes[0].orbit_speed = f32::NEG_INFINITY,
        |s| s.director.as_mut().unwrap().squad_cooldowns[0] = f32::INFINITY,
        |s| s.soul_link_tension = 2.01,
    ];
    for (case, edit) in edits.iter().enumerate() {
        let mut invalid = valid.clone();
        edit(&mut invalid);
        assert_eq!(
            decoder
                .decode_v1(encoder.encode(&invalid).unwrap())
                .unwrap_err(),
            SnapshotError::InvalidSnapshot,
            "case {case}"
        );
    }
    assert!(decoder.decode_v1(encoder.encode(&valid).unwrap()).is_ok());
}
