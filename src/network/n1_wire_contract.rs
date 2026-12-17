//! A populated AVSS V1 fixture shared by the archived and current codecs.
//! Keep collection order intentional: two rows of each kind, not ascending by ID.
use super::snapshot_codec::{SnapshotDecoder, SnapshotEncoder};
use super::snapshot_v1::*;
use crate::content::structures::{STRUCTURE_OBELISK, STRUCTURE_WALL};
use crate::protocol::commands::NetVec2;

fn xy(x: f32, y: f32) -> NetVec2 {
    NetVec2 { x, y }
}

fn hp(current: f32, max: f32) -> Health {
    Health { current, max }
}

fn armor() -> Resistances {
    Resistances {
        flat_armor: 2.5,
        physical_res: 0.125,
        fire_res: 0.25,
        ice_res: 0.5,
        poison_res: 0.75,
        holy_res: 0.0,
    }
}

fn populated_v1() -> World {
    let leader = Boss {
        id: 1,
        pos: xy(512.0, 1024.0),
        vel: xy(-16.0, 32.0),
        facing: xy(0.0, 1.0),
        name: "Archivist".into(),
        skin: 2,
        health: hp(157.5, 200.0),
        resistances: armor(),
        inventory: Inventory {
            weapons: vec![
                WeaponSlot {
                    kind: WeaponId::ArcaneScepter,
                    level: 5,
                    cooldown_timer: 0.125,
                    base_cooldown: 0.75,
                    damage: 35.5,
                    is_evolved: false,
                    limit_break_level: 1,
                    bonus_projectiles: 2,
                },
                WeaponSlot {
                    kind: WeaponId::ChainLightning,
                    level: 8,
                    cooldown_timer: 0.25,
                    base_cooldown: 0.875,
                    damage: 54.0,
                    is_evolved: true,
                    limit_break_level: 3,
                    bonus_projectiles: 1,
                },
            ],
            passives: vec![
                PassiveSlot {
                    kind: PassiveId::StaticCore,
                    level: 3,
                },
                PassiveSlot {
                    kind: PassiveId::GiantHeart,
                    level: 5,
                },
            ],
            level: 12,
            current_xp: 14.5,
            xp_to_next_level: 39.75,
            last_chosen_perk: Some("Static Core".into()),
            perk_announcement_timer: 1.5,
            astral_cloak_charges: 2,
        },
        invulnerable_timer: 0.25,
        poison_timer: 0.625,
        poison_dps: 4.5,
        still_time: 0.375,
        mushroom_still_time: 1.125,
        revive_progress: 0.0,
        dash_cooldown: 0.875,
        blade_squall_angle: 1.25,
        light_bastion_angle: 2.25,
        pending_level_ups: 1,
        pending_relic_choices: 0,
        level_up_options: Some(vec![
            PerkChoice::LimitBreakDamage {
                weapon_idx: 1,
                name: "Chain Lightning".into(),
            },
            PerkChoice::UpgradePassive(PassiveId::StaticCore),
            PerkChoice::UpgradeWeapon(WeaponId::ArcaneScepter),
        ]),
        perk_offer_id: 13_002,
        death_ray: Some((xy(512.0, 1024.0), xy(640.0, 1120.0), 0.375)),
    };
    let mut guest = leader.clone();
    guest.id = 7;
    guest.name = "Wing".into();
    guest.skin = 1;
    guest.pos = xy(608.0, 960.0);
    guest.health = hp(99.5, 175.0);
    guest.inventory.weapons.reverse();
    guest.inventory.passives.reverse();
    guest.inventory.last_chosen_perk = None;
    guest.level_up_options = None;
    guest.perk_offer_id = 0;
    guest.pending_level_ups = 0;
    guest.death_ray = None;

    let hero = Mob {
        id: 9008,
        target_boss_id: Some(7),
        pos: xy(580.5, 1016.25),
        vel: xy(-24.0, 12.5),
        health: hp(455.0, 750.0),
        status: StatusEffects {
            burn_timer: 1.5,
            burn_dps: 9.25,
            slow_timer: 0.75,
            slow_factor: 0.625,
            poison_timer: 2.25,
            poison_dps: 5.75,
            freeze_timer: 0.125,
        },
        tier: 17,
        radius: 38.75,
        is_undead: false,
        is_elite: true,
        is_hero: true,
        hero_enrage_timer: 8.5,
    };
    let mut scout = hero.clone();
    scout.id = 501;
    scout.target_boss_id = None;
    scout.pos = xy(744.0, 988.0);
    scout.vel = xy(-60.0, 16.25);
    scout.health = hp(76.25, 100.0);
    scout.tier = 1;
    scout.radius = 11.0;
    scout.is_undead = true;
    scout.is_elite = false;
    scout.is_hero = false;

    let projectile = Projectile {
        id: 8809,
        pos: xy(500.25, 1100.25),
        vel: xy(-80.5, 301.0),
        damage: 19.5,
        damage_type: DamageType::Ice,
        radius: 9.5,
        faction: Faction::Boss,
        source_weapon: Some(WeaponId::ChainLightning),
        lifetime: 0.875,
    };
    let mut threat = projectile.clone();
    threat.id = 663;
    threat.pos = xy(640.0, 1020.0);
    threat.vel = xy(-301.0, 9.0);
    threat.damage_type = DamageType::Poison;
    threat.faction = Faction::Director;
    threat.source_weapon = None;

    let obelisk = Structure {
        id: 1200,
        pos: xy(700.25, 920.0),
        health: hp(450.0, 780.0),
        resistances: armor(),
        faction: Faction::Director,
        radius: 39.0,
        structure_type: STRUCTURE_OBELISK,
        pulse_timer: 0.125,
        spawn_timer: 1.25,
        lifetime: -1.0,
        max_lifetime: -1.0,
        is_active: true,
        state_timer: 2.75,
    };
    let mut wall = obelisk.clone();
    wall.id = 701;
    wall.pos = xy(790.75, 930.0);
    wall.health = hp(98.0, 150.0);
    wall.structure_type = STRUCTURE_WALL;

    World {
        sequence: 731,
        simulation_tick: 2468,
        game_time: 123.4,
        match_duration_secs: 600.0,
        is_paused: true,
        pause_initiator: Some("Archivist".into()),
        bosses: vec![leader, guest],
        director: Some(Director {
            id: 0,
            points: 91.5,
            income_rate: 3.75,
            total_points_spent: 228.0,
            income_timer: 0.5,
            squad_cooldowns: std::array::from_fn(|i| i as f32 * 0.125),
            altar_cooldown: 1.0,
            altar_max_cooldown: 2.0,
            altar_tier_cooldowns: std::array::from_fn(|i| i as f32 * 0.25),
            wall_cooldown: 0.5,
            wall_max_cooldown: 3.5,
            time_since_last_spawn: 3.75,
            total_mobs_spawned: 998,
            mob_page: 1,
            grade_fury: 3,
            grade_carapace: 4,
            grade_pestilence: 2,
            hero_cooldown: 8.75,
            hero_max_cooldown: 15.5,
        }),
        mobs: vec![hero, scout],
        projectiles: vec![projectile, threat],
        gems: vec![
            Gem {
                id: 12003,
                pos: xy(512.0, 980.0),
                xp_value: 0.0,
                is_magnet: true,
            },
            Gem {
                id: 301,
                pos: xy(515.75, 982.5),
                xp_value: 3.25,
                is_magnet: false,
            },
        ],
        structures: vec![obelisk, wall],
        acid_pools: vec![
            Acid {
                pos: xy(585.0, 1040.0),
                radius: 31.0,
                lifetime: 1.5,
                dps: 8.75,
                corrosive: true,
                is_director_source: false,
            },
            Acid {
                pos: xy(649.25, 1050.5),
                radius: 52.0,
                lifetime: 2.5,
                dps: 11.125,
                corrosive: false,
                is_director_source: true,
            },
        ],
        black_holes: vec![BlackHole {
            id: 1204,
            owner_id: 9008,
            center_pos: xy(595.0, 1009.0),
            radius: 27.5,
            orbit_angle: 0.375,
            orbit_dist: 41.75,
            orbit_speed: 1.125,
            duration: 1.75,
            is_active: true,
            spin_angle: 2.375,
        }],
        lightning_arcs: vec![
            (xy(512.0, 1024.0), xy(580.5, 1016.25), 0.125),
            (xy(580.5, 1016.25), xy(744.0, 988.0), 0.1875),
        ],
        soul_link_tension: 0.625,
    }
}

fn assert_decodes_to_fixture(packet: &[u8], raw: &[u8]) {
    let got = SnapshotDecoder::default().decode_v1(packet).unwrap();
    assert_eq!(
        postcard::to_stdvec(&got).unwrap(),
        raw,
        "decoded V1 fields and order"
    );
    assert_eq!(
        SnapshotEncoder::default().encode(&got).unwrap(),
        packet,
        "exact wire round-trip"
    );
}

fn as_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut s, b| {
        write!(s, "{b:02x}").unwrap();
        s
    })
}

#[test]
fn n1_v1_populated_encoding_and_legacy_decode_are_exact() {
    // Generated by the archived ECS-1.1 production codec, not by this test.
    // See fixtures/n1_v1_populated_provenance.md for the archive and generator hashes.
    let hex: String = include_str!("fixtures/n1_v1_populated.hex")
        .split_whitespace()
        .collect();
    assert!(hex.len().is_multiple_of(2));
    let legacy: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    let fixture = populated_v1();
    assert!(fixture.is_valid());
    let raw = postcard::to_stdvec(&fixture).unwrap();
    let mut encoder = SnapshotEncoder::default();
    let current = encoder.encode(&fixture).unwrap();
    assert_eq!(current, legacy, "V1 wire bytes changed");
    assert_decodes_to_fixture(&legacy, &raw);
    assert_decodes_to_fixture(current, &raw);
    // Printed only with --show-output/--nocapture; used to drive the archived decoder.
    println!("N1_PACKET:{}", as_hex(current));
    println!("N1_RAW:{}", as_hex(&raw));
}
