use super::{Fields, damage_tag, faction_tag};
use crate::ecs::{mobs::MobRef, projectiles::ProjectileRef, components::{combat::{Health, Resistances, StatusEffects}, inventory::WeaponType}, world::World};
pub(super) fn weapon_tag(value: WeaponType) -> &'static str {
    match value {
        WeaponType::WindBlade => "WindBlade",
        WeaponType::FireAura => "FireAura",
        WeaponType::ArcaneScepter => "ArcaneScepter",
        WeaponType::HolyHammer => "HolyHammer",
        WeaponType::IceShards => "IceShards",
        WeaponType::PoisonOrbs => "PoisonOrbs",
        WeaponType::ExecutionerAxe => "ExecutionerAxe",
        WeaponType::CelestialBow => "CelestialBow",
        WeaponType::ThunderOrb => "ThunderOrb",
        WeaponType::BloodDaggers => "BloodDaggers",
        WeaponType::SingularityOrb => "SingularityOrb",
        WeaponType::ChainFrost => "ChainFrost",
        WeaponType::BrimstoneRay => "BrimstoneRay",
        WeaponType::MissileSwarm => "MissileSwarm",
        WeaponType::ChainLightning => "ChainLightning",
        WeaponType::DivineBell => "DivineBell",
        WeaponType::SoulPhantoms => "SoulPhantoms",
        WeaponType::AegisOrbiters => "AegisOrbiters",
        WeaponType::FallingLuminary => "FallingLuminary",
        WeaponType::VoidRift => "VoidRift",
        WeaponType::SacredScriptures => "SacredScriptures",
        WeaponType::FaithBoomerang => "FaithBoomerang",
        WeaponType::CursedChalice => "CursedChalice",
        WeaponType::VampiricAura => "VampiricAura",
        WeaponType::RunicPrism => "RunicPrism",
        WeaponType::AbyssalBeam => "AbyssalBeam",
        WeaponType::ChronoStasis => "ChronoStasis",
        WeaponType::AstralCloak => "AstralCloak",
        WeaponType::BladeSquall => "BladeSquall",
        WeaponType::NetherBlaze => "NetherBlaze",
        WeaponType::DeathRay => "DeathRay",
        WeaponType::LightBastion => "LightBastion",
        WeaponType::BlizzardStorm => "BlizzardStorm",
        WeaponType::ToxicPestilence => "ToxicPestilence",
        WeaponType::WhirlwindCleaver => "WhirlwindCleaver",
        WeaponType::StarfallBarrage => "StarfallBarrage",
        WeaponType::ThunderstormWrath => "ThunderstormWrath",
        WeaponType::BloodHarvest => "BloodHarvest",
        WeaponType::EventHorizon => "EventHorizon",
        WeaponType::AbsoluteZero => "AbsoluteZero",
        WeaponType::InfernalCataclysm => "InfernalCataclysm",
        WeaponType::DoomsdayBarrage => "DoomsdayBarrage",
        WeaponType::StormGodWrath => "StormGodWrath",
        WeaponType::CathedralAura => "CathedralAura",
        WeaponType::BansheeWail => "BansheeWail",
        WeaponType::InvincibleBastion => "InvincibleBastion",
        WeaponType::ArmageddonStorm => "ArmageddonStorm",
        WeaponType::SingularityCollapse => "SingularityCollapse",
        WeaponType::InfernalLiturgy => "InfernalLiturgy",
        WeaponType::HeavenlyJudgment => "HeavenlyJudgment",
        WeaponType::BloodDeluge => "BloodDeluge",
        WeaponType::SoulFeast => "SoulFeast",
        WeaponType::SpatialShatter => "SpatialShatter",
        WeaponType::ApocalypseCascade => "ApocalypseCascade",
        WeaponType::InfiniteDilation => "InfiniteDilation",
        WeaponType::BloodEmperorShroud => "BloodEmperorShroud",
    }
}
fn mob(out: &mut Fields, p: &str, value: MobRef<'_>) {
    let MobRef { id, target_boss_id, pos, vel, speed, health, resistances, status, damage, tier, radius, is_undead, is_elite, knockback_immune, knockback_vel, attack_timer, is_hero, hero_enrage_timer, hero_skill_timers, attack_count, has_duplicated, owner_hero_id, last_hit_boss_id } = value;
    out.index(format!("{p}.id"), id);
    out.maybe_u8(&format!("{p}.target_boss_id"), target_boss_id);
    out.vec2(&format!("{p}.pos"), pos);
    out.vec2(&format!("{p}.vel"), vel);
    out.bits(format!("{p}.speed"), speed);
    let Health { current, max } = health;
    out.bits(format!("{p}.health.current"), *current);
    out.bits(format!("{p}.health.max"), *max);
    let Resistances { flat_armor, physical_res, fire_res, ice_res, poison_res, holy_res } = resistances;
    out.bits(format!("{p}.resistances.flat_armor"), *flat_armor);
    out.bits(format!("{p}.resistances.physical_res"), *physical_res);
    out.bits(format!("{p}.resistances.fire_res"), *fire_res);
    out.bits(format!("{p}.resistances.ice_res"), *ice_res);
    out.bits(format!("{p}.resistances.poison_res"), *poison_res);
    out.bits(format!("{p}.resistances.holy_res"), *holy_res);
    status_fields(out, &p, status);
    out.bits(format!("{p}.damage"), damage);
    out.u8(format!("{p}.tier"), tier);
    out.bits(format!("{p}.radius"), radius);
    out.flag(format!("{p}.is_undead"), is_undead);
    out.flag(format!("{p}.is_elite"), is_elite);
    out.flag(format!("{p}.knockback_immune"), knockback_immune);
    out.vec2(&format!("{p}.knockback_vel"), knockback_vel);
    out.bits(format!("{p}.attack_timer"), attack_timer);
    out.flag(format!("{p}.is_hero"), is_hero);
    out.bits(format!("{p}.hero_enrage_timer"), hero_enrage_timer);
    for (i, bits) in hero_skill_timers.into_iter().enumerate() { out.bits(format!("{p}.hero_skill_timers[{i}]"), bits); }
    out.u32(format!("{p}.attack_count"), attack_count);
    out.flag(format!("{p}.has_duplicated"), has_duplicated);
    out.maybe_index(&format!("{p}.owner_hero_id"), owner_hero_id);
    out.maybe_u8(&format!("{p}.last_hit_boss_id"), last_hit_boss_id);
}
fn projectile(out: &mut Fields, p: &str, value: ProjectileRef<'_>) {
    let ProjectileRef { id, pos, prev_pos, vel, damage, damage_type, armor_penetration, lifetime, radius, pierce, faction, owner_boss_id, source_weapon, homing_strength, row_lifetime: _ } = value;
    out.index(format!("{p}.id"), id);
    out.vec2(&format!("{p}.pos"), pos);
    out.vec2(&format!("{p}.prev_pos"), prev_pos);
    out.vec2(&format!("{p}.vel"), vel);
    out.bits(format!("{p}.damage"), damage);
    out.u8(format!("{p}.damage_type"), damage_tag(damage_type));
    out.bits(format!("{p}.armor_penetration"), armor_penetration);
    out.bits(format!("{p}.lifetime"), lifetime);
    out.bits(format!("{p}.radius"), radius);
    out.u8(format!("{p}.pierce"), pierce);
    out.u8(format!("{p}.faction"), faction_tag(faction));
    out.maybe_u8(&format!("{p}.owner_boss_id"), owner_boss_id);
    out.maybe_str(&format!("{p}.source_weapon"), source_weapon.map(weapon_tag));
    out.bits(format!("{p}.homing_strength"), homing_strength);
}
fn status_fields(out: &mut Fields, p: &str, status: &StatusEffects) {
    let (burn, poison) = status.observer_owners();
    out.bits(format!("{p}.burn_timer"), status.burn_timer);
    out.bits(format!("{p}.burn_dps"), status.burn_dps);
    out.flag(format!("{p}.burned_this_tick"), status.burned_this_tick);
    out.bits(format!("{p}.slow_timer"), status.slow_timer);
    out.bits(format!("{p}.slow_factor"), status.slow_factor);
    out.bits(format!("{p}.poison_timer"), status.poison_timer);
    out.bits(format!("{p}.poison_dps"), status.poison_dps);
    out.bits(format!("{p}.freeze_timer"), status.freeze_timer);
    out.maybe_u8(&format!("{p}.burn.owner"), burn);
    out.maybe_u8(&format!("{p}.poison.owner"), poison);
}
pub(super) fn record(out: &mut Fields, world: &World) {
    out.index("mobs.count", world.mobs.len());
    for (slot, row) in world.mobs.iter().enumerate() { mob(out, &format!("mobs[{slot}]"), row); }
    out.index("projectiles.count", world.projectiles.len());
    for (slot, row) in world.projectiles.iter().enumerate() { projectile(out, &format!("projectiles[{slot}]"), row); }
}
