//! Independent original-row oracle for structure cleanup and ordered rewards.
use super::*;
use crate::content::structures::{STRUCTURE_ALTAR, STRUCTURE_OBELISK, STRUCTURE_WALL};
use crate::ecs::world::StructureEntity;
use crate::ecs::components::combat::Health;
use crate::presentation::PresentationEvent;

fn item(i: usize, kind: u8, alive: bool, active: bool) -> StructureEntity {
    let k = i as f32;
    StructureEntity {
        id: 30_000 + i, pos: Vec2::new(1400.0+k, 1700.0-k*0.125),
        health: Health { current: if alive { 120.0+k } else { 0.0 }, max: 129.0+k },
        resistances: Resistances {
            flat_armor:k*0.125, physical_res: k*0.001, fire_res: -0.12,
            ice_res: 0.25, poison_res: 0.4, holy_res: -0.21,
        },
        faction: Faction::Director, radius: 20.0+k*0.01, structure_type: kind,
        pulse_timer: k * 0.1, spawn_timer: k * 0.2,
        lifetime: 22.0+k*0.01, max_lifetime: 60.0+k*0.1,
        is_active: active, state_timer: 10.0+k,
    }
}

// All columns, recorded bit-for-bit, not a digest that might omit a copied column.
fn shape(s: crate::ecs::structures::StructureRef<'_>) -> (usize, u8, Faction, bool, [u32; 16]) {
    (s.id, s.structure_type, s.faction, s.is_active,
     [s.pos.x.to_bits(),s.pos.y.to_bits(),s.health.current.to_bits(),s.health.max.to_bits(),
      s.resistances.flat_armor.to_bits(),s.resistances.physical_res.to_bits(),s.resistances.fire_res.to_bits(),
      s.resistances.ice_res.to_bits(),s.resistances.poison_res.to_bits(),s.resistances.holy_res.to_bits(),
      s.radius.to_bits(),s.pulse_timer.to_bits(),s.spawn_timer.to_bits(),s.lifetime.to_bits(),
      s.max_lifetime.to_bits(),s.state_timer.to_bits()])
}

#[derive(Default)]
struct SoundOrder(Vec<&'static str>);
impl PresentationSink for SoundOrder {
    fn enabled(&self) -> bool { true }
    fn emit(&mut self, value: PresentationEvent<'_>) {
        if let PresentationEvent::Shake(d) = value {
            self.0.push(match d as u32 { 6 => "wall", 14 => "altar", 25 => "obelisk", _ => "other" });
        }
    }
}

#[test]
fn step5d_structure_death_stable_all_columns_order_and_single_rewards() {
    let mut world = World::seeded(81, true);
    world.bosses.human_controlled[0] = true;
    world.structures.clear();
    world.structures.reserve(2_100);
    let mut deleted = Vec::new();
    for physical in 0..2_048 {
        let i = (physical * 177) % 2_048;
        let (kind, alive, active) = match physical {
            2 => (STRUCTURE_WALL, false, false),
            117 => (STRUCTURE_OBELISK, false, true),
            255 => (STRUCTURE_OBELISK, false, false),
            881 => (STRUCTURE_ALTAR, false, false),
            1500 => (STRUCTURE_WALL, false, false),
            _ => (STRUCTURE_WALL, true, false),
        };
        let s = item(i, kind, alive, active);
        if !alive && (kind != STRUCTURE_OBELISK || active) {
            world.structure_contributors.entry(s.id).or_default().insert(1);
            if kind == STRUCTURE_OBELISK {
                world.obelisk_contributors.entry(s.id).or_default().insert(1);
            }
            deleted.push((s.id, s.pos, kind));
        }
        world.structures.push(s);
    }
    let cap = world.structures.capacity();
    let mut oracle = world.structures.clone();
    // Original slot rules for the rare event branch; expected rows kept in original order.
    let reset = crate::content::structures::OBELISK_BASE_HP_PER_BOSS;
    oracle.retain_mut(|row| {
        if row.health.is_alive() { return true; }
        if *row.structure_type != STRUCTURE_OBELISK { return false; }
        if *row.is_active {
            *row.is_active=false;
            row.health.current=reset;
            row.health.max=reset;
            *row.state_timer=0.0;
        }
        true
    });
    let mut scratch = CombatScratch::default();
    let mut presentation = SoundOrder::default();
    let rng = world.simulation_rng_preview();
    world.run_authoritative(|world| collect_structure_deaths_and_rewards(&mut presentation, world, &mut scratch));
    assert_eq!(world.structures.capacity(), cap);
    let observed: Vec<_> = world.structures.iter().map(shape).collect();
    assert_eq!(observed, oracle.iter().map(shape).collect::<Vec<_>>());
    assert_eq!(presentation.0, ["wall","obelisk","altar","wall"]);
    assert_eq!(world.boss_altars_destroyed_total, 1);
    assert_eq!(world.boss_obelisks_deactivated_total, 1);
    assert_eq!(world.bosses.pending_relic_choices[0], 1);
    assert_eq!(world.simulation_rng_preview(), rng);
    let drops: Vec<_> = deleted.iter().map(|&(id,pos,kind)| {
        let wall = kind == STRUCTURE_WALL;
        (id*3, pos, if wall {15.0_f32.to_bits()} else {0}, !wall)
    }).collect();
    assert_eq!(scratch.dropped_gems.iter().map(|x| (x.id,x.pos,x.xp_value.to_bits(),x.is_magnet))
        .collect::<Vec<_>>(), drops);
    for &(id,_,kind) in &deleted {
        if kind != STRUCTURE_WALL { assert!(!world.structure_contributors.contains_key(&id)); }
        if kind == STRUCTURE_OBELISK { assert!(!world.obelisk_contributors.contains_key(&id)); }
    }
    scratch.dropped_gems.clear();
    presentation.0.clear();
    world.run_authoritative(|world| collect_structure_deaths_and_rewards(&mut presentation, world, &mut scratch));
    assert!(presentation.0.is_empty() && scratch.dropped_gems.is_empty());
    assert_eq!(world.bosses.pending_relic_choices[0], 1);
    assert_eq!(world.simulation_rng_preview(), rng);
    assert_eq!(world.structures.iter().map(shape).collect::<Vec<_>>(), observed);
}
