use super::World;
use crate::content::mobs::spawn_single_mob_at_pos;
use crate::ecs::components::combat::{DamagePacket, DamageType, Faction};
use crate::ecs::systems::tick::step_match;
use crate::ecs::world::{MobEntity, ProjectileEntity, SoulGemEntity};
use macroquad::prelude::{vec2, Vec2};
use serde_json::{json, Value};

pub(crate) fn gem(g: &SoulGemEntity) -> Value {
    json!({"id": g.id, "pos": g.pos.to_array(), "xp": g.xp_value, "magnet": g.is_magnet})
}

fn mob(m: &MobEntity) -> Value {
    json!({
        "id": m.id, "target_boss_id": m.target_boss_id, "pos": m.pos.to_array(),
        "vel": m.vel.to_array(), "speed": m.speed, "health": m.health,
        "resistances": m.resistances, "status": m.status, "status_internal": m.status.audit_internal(),
        "damage": m.damage, "tier": m.tier, "radius": m.radius, "undead": m.is_undead,
        "elite": m.is_elite, "knockback_immune": m.knockback_immune,
        "knockback_vel": m.knockback_vel.to_array(), "attack_timer": m.attack_timer,
        "hero": m.is_hero, "hero_enrage_timer": m.hero_enrage_timer, "hero_skill_timers": m.hero_skill_timers,
        "attack_count": m.attack_count, "has_duplicated": m.has_duplicated,
        "owner_hero_id": m.owner_hero_id, "last_hit_boss_id": m.last_hit_boss_id
    })
}

pub(crate) fn checkpoint(w: &World) {
    println!("{}", json!({"event": "checkpoint", "tick": w.simulation_tick,
        "mobs": w.mobs.iter().map(mob).collect::<Vec<_>>(),
        "gems": w.gems.iter().map(gem).collect::<Vec<_>>(),
        "next_id": w.next_entity_id, "rng": w.simulation_rng.audit_words(),
        "rng_preview": w.simulation_rng_preview(), "pending_damage": w.pending_damage_count()}));
}

fn fire(w: &mut World, damage_type: DamageType, damage: f32) {
    let id = w.alloc_id();
    let pos = vec2(1170.0, 1400.0);
    w.projectiles.push(ProjectileEntity { id, pos, prev_pos: pos, vel: Vec2::X * 1800.0,
        damage, damage_type, armor_penetration: 0.0, lifetime: 1.0,
        radius: 6.0, pierce: 1, faction: Faction::Boss, owner_boss_id: Some(w.bosses[0].id),
        source_weapon: None, homing_strength: 0.0 });
    println!("{}", json!({"event":"fire", "projectile":id, "type":damage_type, "damage":damage,
                          "pos":pos.to_array(), "velocity":[1800,0]}));
}

pub(crate) fn run() {
    let mut world = World::seeded(202, true);
    world.bosses[0].human_controlled = true;
    world.bosses[0].boss_pos = vec2(2000.0, 1400.0);
    world.bosses[0].boss_inventory.weapons.clear();
    checkpoint(&world);
    let mut victim = 0;
    let mut survivor = 0;
    for tick in 1..=6 {
        println!("{}", json!({"event":"begin", "tick":tick}));
        world.run_authoritative(|w| match tick {
            1 => {
                for y in [1100.0, 1400.0, 1700.0] {
                    spawn_single_mob_at_pos(w, 1, vec2(1200.0, y));
                }
                victim = w.mobs[1].id;
                survivor = w.mobs[2].id;
            }
            2 => fire(w, DamageType::Ice, 5.0),
            3 => fire(w, DamageType::True, 1000.0),
            4 => spawn_single_mob_at_pos(w, 2, vec2(1200.0, 1400.0)),
            5 => {
                for (index, id) in [(1, victim), (2, survivor)] {
                    let hit = DamagePacket::mob(None, index, id, 3.0, DamageType::True, 0.0)
                        .with_owner(Some(w.bosses[0].id));
                    println!("{}", json!({"event":"enqueue","packet":hit}));
                    w.damage_queue.push(hit);
                }
            }
            _ => {}
        });
        step_match(&mut world, None, |_| {}).unwrap();
        checkpoint(&world);
    }
}

