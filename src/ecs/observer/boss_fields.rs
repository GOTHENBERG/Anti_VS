//! Diagnostic only: dense roster, stored inventory and offer/action order.
use super::{Atom, Fields};
use crate::ecs::{
    bosses::BossRef,
    components::{
        combat::{Health, Resistances},
        inventory::*,
    },
    systems::tick::{AcceptedRemoteDash, BossInput},
    world::BossRoster,
};
fn weapon(tag: WeaponType) -> u8 {
    match tag {
        WeaponType::WindBlade => 0,
        WeaponType::FireAura => 1,
        WeaponType::ArcaneScepter => 2,
        WeaponType::HolyHammer => 3,
        WeaponType::IceShards => 4,
        WeaponType::PoisonOrbs => 5,
        WeaponType::ExecutionerAxe => 6,
        WeaponType::CelestialBow => 7,
        WeaponType::ThunderOrb => 8,
        WeaponType::BloodDaggers => 9,
        WeaponType::SingularityOrb => 10,
        WeaponType::ChainFrost => 11,
        WeaponType::BrimstoneRay => 12,
        WeaponType::MissileSwarm => 13,
        WeaponType::ChainLightning => 14,
        WeaponType::DivineBell => 15,
        WeaponType::SoulPhantoms => 16,
        WeaponType::AegisOrbiters => 17,
        WeaponType::FallingLuminary => 18,
        WeaponType::VoidRift => 19,
        WeaponType::SacredScriptures => 20,
        WeaponType::FaithBoomerang => 21,
        WeaponType::CursedChalice => 22,
        WeaponType::VampiricAura => 23,
        WeaponType::RunicPrism => 24,
        WeaponType::AbyssalBeam => 25,
        WeaponType::ChronoStasis => 26,
        WeaponType::AstralCloak => 27,
        WeaponType::BladeSquall => 28,
        WeaponType::NetherBlaze => 29,
        WeaponType::DeathRay => 30,
        WeaponType::LightBastion => 31,
        WeaponType::BlizzardStorm => 32,
        WeaponType::ToxicPestilence => 33,
        WeaponType::WhirlwindCleaver => 34,
        WeaponType::StarfallBarrage => 35,
        WeaponType::ThunderstormWrath => 36,
        WeaponType::BloodHarvest => 37,
        WeaponType::EventHorizon => 38,
        WeaponType::AbsoluteZero => 39,
        WeaponType::InfernalCataclysm => 40,
        WeaponType::DoomsdayBarrage => 41,
        WeaponType::StormGodWrath => 42,
        WeaponType::CathedralAura => 43,
        WeaponType::BansheeWail => 44,
        WeaponType::InvincibleBastion => 45,
        WeaponType::ArmageddonStorm => 46,
        WeaponType::SingularityCollapse => 47,
        WeaponType::InfernalLiturgy => 48,
        WeaponType::HeavenlyJudgment => 49,
        WeaponType::BloodDeluge => 50,
        WeaponType::SoulFeast => 51,
        WeaponType::SpatialShatter => 52,
        WeaponType::ApocalypseCascade => 53,
        WeaponType::InfiniteDilation => 54,
        WeaponType::BloodEmperorShroud => 55,
    }
}
fn passive(tag: PassiveType) -> u8 {
    match tag {
        PassiveType::SpeedGloves => 0,
        PassiveType::GiantHeart => 1,
        PassiveType::CooldownTome => 2,
        PassiveType::LightArmor => 3,
        PassiveType::FrostRing => 4,
        PassiveType::CorrosiveFlask => 5,
        PassiveType::CrimsonHeartstone => 6,
        PassiveType::EagleScope => 7,
        PassiveType::ChronoHourglass => 8,
        PassiveType::MagnetSphere => 9,
        PassiveType::TeslaCoil => 10,
        PassiveType::FortuneCoin => 11,
        PassiveType::PrismaticFocus => 12,
        PassiveType::TitanAegis => 13,
        PassiveType::RevivalPhylactery => 14,
        PassiveType::ElderMageShard => 15,
        PassiveType::DoomedBlade => 16,
        PassiveType::OccultPrism => 17,
        PassiveType::SolarRelic => 18,
        PassiveType::StaticCore => 19,
        PassiveType::ColossalEye => 20,
        PassiveType::BlessedHeart => 21,
        PassiveType::Pyromaniac => 22,
        PassiveType::SoulHarvester => 23,
        PassiveType::DivinityAura => 24,
        PassiveType::UkuleleResonance => 25,
        PassiveType::FateWeaver => 26,
        PassiveType::CalamityMortar => 27,
        PassiveType::SporeMushroom => 28,
        PassiveType::TwinPrism => 29,
        PassiveType::AbyssalBrazier => 30,
        PassiveType::AbyssalCurseStone => 31,
        PassiveType::MoonDew => 32,
        PassiveType::GoldenSeal => 33,
        PassiveType::TitanBloodArmor => 34,
        PassiveType::FrenzyIchor => 35,
        PassiveType::MartyrVanguard => 36,
    }
}
fn health(out: &mut Fields, p: &str, v: &Health) {
    let Health { current, max } = v;
    out.bits(format!("{p}.current"), *current);
    out.bits(format!("{p}.max"), *max);
}
fn resistances(out: &mut Fields, p: &str, v: &Resistances) {
    let Resistances {
        flat_armor,
        physical_res,
        fire_res,
        ice_res,
        poison_res,
        holy_res,
    } = v;
    out.bits(format!("{p}.flat_armor"), *flat_armor);
    out.bits(format!("{p}.physical_res"), *physical_res);
    out.bits(format!("{p}.fire_res"), *fire_res);
    out.bits(format!("{p}.ice_res"), *ice_res);
    out.bits(format!("{p}.poison_res"), *poison_res);
    out.bits(format!("{p}.holy_res"), *holy_res);
}
fn damage_types(out: &mut Fields, p: &str, v: &DamageTypeBreakdown) {
    let DamageTypeBreakdown {
        physical,
        fire,
        ice,
        poison,
        holy,
        true_damage,
    } = v;
    out.bits(format!("{p}.physical"), *physical);
    out.bits(format!("{p}.fire"), *fire);
    out.bits(format!("{p}.ice"), *ice);
    out.bits(format!("{p}.poison"), *poison);
    out.bits(format!("{p}.holy"), *holy);
    out.bits(format!("{p}.true_damage"), *true_damage);
}
fn capture_damage_stats(out: &mut Fields, p: &str, v: &BossDamageStats) {
    let BossDamageStats {
        melee_recent,
        ranged_recent,
        hazard_recent,
        type_recent,
        melee_total,
        ranged_total,
        hazard_total,
        type_total,
        melee_hits_count,
        ranged_hits_count,
        hazard_hits_count,
        full_health_lethal_hits,
    } = v;
    out.bits(format!("{p}.melee_recent"), *melee_recent);
    out.bits(format!("{p}.ranged_recent"), *ranged_recent);
    out.bits(format!("{p}.hazard_recent"), *hazard_recent);
    damage_types(out, &format!("{p}.type_recent"), type_recent);
    out.bits(format!("{p}.melee_total"), *melee_total);
    out.bits(format!("{p}.ranged_total"), *ranged_total);
    out.bits(format!("{p}.hazard_total"), *hazard_total);
    damage_types(out, &format!("{p}.type_total"), type_total);
    out.index(format!("{p}.melee_hits_count"), *melee_hits_count);
    out.index(format!("{p}.ranged_hits_count"), *ranged_hits_count);
    out.index(format!("{p}.hazard_hits_count"), *hazard_hits_count);
    out.index(
        format!("{p}.full_health_lethal_hits"),
        *full_health_lethal_hits,
    );
}
fn weapon_slot(out: &mut Fields, p: &str, v: &WeaponSlot) {
    let WeaponSlot {
        kind,
        level,
        cooldown_timer,
        base_cooldown,
        damage,
        is_evolved,
        limit_break_level,
        bonus_projectiles,
    } = v;
    out.u8(format!("{p}.kind"), weapon(*kind));
    out.u8(format!("{p}.level"), *level);
    out.bits(format!("{p}.cooldown_timer"), *cooldown_timer);
    out.bits(format!("{p}.base_cooldown"), *base_cooldown);
    out.bits(format!("{p}.damage"), *damage);
    out.flag(format!("{p}.is_evolved"), *is_evolved);
    out.u32(format!("{p}.limit_break_level"), *limit_break_level);
    out.u32(format!("{p}.bonus_projectiles"), *bonus_projectiles);
}
fn passive_slot(out: &mut Fields, p: &str, v: &PassiveSlot) {
    let PassiveSlot { kind, level } = v;
    out.u8(format!("{p}.kind"), passive(*kind));
    out.u8(format!("{p}.level"), *level);
}
fn inventory(out: &mut Fields, p: &str, v: &BossInventory) {
    let BossInventory {
        weapons,
        passives,
        level,
        current_xp,
        xp_to_next_level,
        magnet_radius,
        melee_damage_recent,
        ranged_damage_recent,
        damage_stats,
        last_chosen_perk,
        perk_announcement_timer,
        has_used_phylactery_revive,
        bonus_move_speed_multiplier,
        astral_cloak_charges,
        astral_cloak_timer,
        infinite_dilation_timer,
        scriptures_orbit_angle,
    } = v;
    out.index(format!("{p}.weapons.count"), weapons.len());
    for (i, v) in weapons.iter().enumerate() {
        let q = format!("{p}.weapons[{i}]");
        weapon_slot(out, &q, v);
    }
    out.index(format!("{p}.passives.count"), passives.len());
    for (i, v) in passives.iter().enumerate() {
        let q = format!("{p}.passives[{i}]");
        passive_slot(out, &q, v);
    }
    out.u32(format!("{p}.level"), *level);
    out.bits(format!("{p}.current_xp"), *current_xp);
    out.bits(format!("{p}.xp_to_next_level"), *xp_to_next_level);
    out.bits(format!("{p}.magnet_radius"), *magnet_radius);
    out.bits(format!("{p}.melee_damage_recent"), *melee_damage_recent);
    out.bits(format!("{p}.ranged_damage_recent"), *ranged_damage_recent);
    capture_damage_stats(out, &format!("{p}.damage_stats"), damage_stats);
    out.maybe_str(
        &format!("{p}.last_chosen_perk"),
        last_chosen_perk.as_deref(),
    );
    out.bits(
        format!("{p}.perk_announcement_timer"),
        *perk_announcement_timer,
    );
    out.flag(
        format!("{p}.has_used_phylactery_revive"),
        *has_used_phylactery_revive,
    );
    out.bits(
        format!("{p}.bonus_move_speed_multiplier"),
        *bonus_move_speed_multiplier,
    );
    out.u8(format!("{p}.astral_cloak_charges"), *astral_cloak_charges);
    out.bits(format!("{p}.astral_cloak_timer"), *astral_cloak_timer);
    out.bits(
        format!("{p}.infinite_dilation_timer"),
        *infinite_dilation_timer,
    );
    out.bits(
        format!("{p}.scriptures_orbit_angle"),
        *scriptures_orbit_angle,
    );
}
fn boss(out: &mut Fields, p: &str, v: BossRef<'_>) {
    let BossRef {
        id,
        boss_pos,
        boss_vel,
        boss_facing,
        boss_skin,
        boss_dash_cooldown,
        boss_invulnerable_timer,
        boss_policy_think_ticks,
        boss_policy_has_cached_action,
        boss_policy_move_dir,
        boss_policy_move_mag,
        boss_policy_dash,
        boss_policy_dash_dir,
        boss_policy_rest,
        boss_still_time,
        boss_damage_taken_timer,
        boss_mushroom_still_time,
        boss_poison_timer,
        boss_poison_dps,
        blade_squall_angle,
        light_bastion_angle,
        death_ray_active,
        revive_progress,
        revive_target_id,
        pending_level_ups,
        pending_relic_choices,
        human_controlled,
        perk_offer_id,
        input_move_dir,
        input_aim_dir,
        input_dash_pressed,
        accepted_remote_dash,
        boss_name,
        boss_health,
        boss_resistances,
        boss_inventory,
        level_up_options,
        waypoints,
        row_lifetime: _,
    } = v;
    out.u8(format!("{p}.id"), id);
    out.vec2(&format!("{p}.boss_pos"), boss_pos);
    out.vec2(&format!("{p}.boss_vel"), boss_vel);
    out.vec2(&format!("{p}.boss_facing"), boss_facing);
    out.u8(format!("{p}.boss_skin"), boss_skin);
    out.bits(format!("{p}.boss_dash_cooldown"), boss_dash_cooldown);
    out.bits(
        format!("{p}.boss_invulnerable_timer"),
        boss_invulnerable_timer,
    );
    out.u32(
        format!("{p}.boss_policy_think_ticks"),
        boss_policy_think_ticks,
    );
    out.flag(
        format!("{p}.boss_policy_has_cached_action"),
        boss_policy_has_cached_action,
    );
    out.vec2(&format!("{p}.boss_policy_move_dir"), boss_policy_move_dir);
    out.bits(format!("{p}.boss_policy_move_mag"), boss_policy_move_mag);
    out.flag(format!("{p}.boss_policy_dash"), boss_policy_dash);
    out.vec2(&format!("{p}.boss_policy_dash_dir"), boss_policy_dash_dir);
    out.flag(format!("{p}.boss_policy_rest"), boss_policy_rest);
    out.bits(format!("{p}.boss_still_time"), boss_still_time);
    out.bits(
        format!("{p}.boss_damage_taken_timer"),
        boss_damage_taken_timer,
    );
    out.bits(
        format!("{p}.boss_mushroom_still_time"),
        boss_mushroom_still_time,
    );
    out.bits(format!("{p}.boss_poison_timer"), boss_poison_timer);
    out.bits(format!("{p}.boss_poison_dps"), boss_poison_dps);
    out.bits(format!("{p}.blade_squall_angle"), blade_squall_angle);
    out.bits(format!("{p}.light_bastion_angle"), light_bastion_angle);
    out.flag(
        format!("{p}.death_ray_active.present"),
        death_ray_active.is_some(),
    );
    if let Some((from, to, width)) = death_ray_active {
        out.vec2(&format!("{p}.death_ray_active.0"), from);
        out.vec2(&format!("{p}.death_ray_active.1"), to);
        out.bits(format!("{p}.death_ray_active.2"), width);
    }
    out.bits(format!("{p}.revive_progress"), revive_progress);
    out.maybe_u8(&format!("{p}.revive_target_id"), revive_target_id);
    out.index(format!("{p}.pending_level_ups"), pending_level_ups);
    out.index(format!("{p}.pending_relic_choices"), pending_relic_choices);
    out.flag(format!("{p}.human_controlled"), human_controlled);
    out.u64(format!("{p}.perk_offer_id"), perk_offer_id);
    out.vec2(&format!("{p}.input_move_dir"), input_move_dir);
    out.vec2(&format!("{p}.input_aim_dir"), input_aim_dir);
    out.flag(format!("{p}.input_dash_pressed"), input_dash_pressed);
    out.flag(
        format!("{p}.accepted_remote_dash.present"),
        accepted_remote_dash.is_some(),
    );
    if let Some(AcceptedRemoteDash {
        action_id,
        input: BossInput {
            movement,
            aim,
            dash,
        },
    }) = accepted_remote_dash
    {
        out.u64(format!("{p}.accepted_remote_dash.action_id"), action_id);
        out.vec2(&format!("{p}.accepted_remote_dash.movement"), movement);
        out.vec2(&format!("{p}.accepted_remote_dash.aim"), aim);
        out.flag(format!("{p}.accepted_remote_dash.dash"), dash);
    }
    out.put(format!("{p}.boss_name"), Atom::Text(boss_name.to_string()));
    health(out, &format!("{p}.boss_health"), boss_health);
    resistances(out, &format!("{p}.boss_resistances"), boss_resistances);
    inventory(out, &format!("{p}.boss_inventory"), boss_inventory);
    out.flag(
        format!("{p}.perk.offer.present"),
        level_up_options.is_some(),
    );
    if let Some(offers) = level_up_options {
        out.index(format!("{p}.perk.offer.count"), offers.len());
        for (i, offer) in offers.iter().enumerate() {
            perk(out, &format!("{p}.perk.offer[{i}]"), offer);
        }
    }
    out.index(format!("{p}.waypoints.count"), waypoints.len());
    for (i, v) in waypoints.iter().enumerate() {
        let q = format!("{p}.waypoints[{i}]");
        out.vec2(&q, *v);
    }
}
fn perk(out: &mut Fields, p: &str, offer: &PerkChoice) {
    let tag = match offer {
        PerkChoice::UpgradeWeapon(x) => {
            out.u8(format!("{p}.weapon"), weapon(*x));
            0
        }
        PerkChoice::UpgradePassive(x) => {
            out.u8(format!("{p}.passive"), passive(*x));
            1
        }
        PerkChoice::EvolveWeapon { from, to } => {
            out.u8(format!("{p}.from"), weapon(*from));
            out.u8(format!("{p}.to"), weapon(*to));
            2
        }
        PerkChoice::LimitBreakDamage { .. } => 3,
        PerkChoice::LimitBreakCooldown { .. } => 4,
        PerkChoice::LimitBreakProjectiles { .. } => 5,
        PerkChoice::LimitBreakTitanVigor => 6,
        PerkChoice::LimitBreakAdaptiveArmor => 7,
        PerkChoice::LimitBreakPredatorSpeed => 8,
    };
    out.u8(format!("{p}.tag"), tag);
    if let PerkChoice::LimitBreakDamage { weapon_idx, name }
    | PerkChoice::LimitBreakCooldown { weapon_idx, name }
    | PerkChoice::LimitBreakProjectiles { weapon_idx, name } = offer
    {
        out.index(format!("{p}.weapon_idx"), *weapon_idx);
        out.put(format!("{p}.name"), Atom::Text(name.clone()));
    }
}
pub(super) fn capture(out: &mut Fields, bosses: &BossRoster) {
    out.index("bosses.count", bosses.len());
    for (slot, row) in bosses.iter().enumerate() {
        boss(out, &format!("bosses[{slot}]"), row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::world::World;
    fn fields(world: &World) -> Vec<super::super::Field> {
        let mut f = Fields::default();
        capture(&mut f, &world.bosses);
        f.0
    }
    #[test]
    fn nested_weapon_bits_hidden_damage_and_offer_order_change_record() {
        let mut w = World::seeded(31, true);
        w.bosses.boss_inventory[0].weapons.push(WeaponSlot {
            kind: WeaponType::WindBlade,
            level: 1,
            cooldown_timer: 0.0,
            base_cooldown: 1.0,
            damage: 1.0,
            is_evolved: false,
            limit_break_level: 0,
            bonus_projectiles: 0,
        });
        let old = fields(&w);
        w.bosses.boss_inventory[0]
            .weapons
            .last_mut()
            .unwrap()
            .cooldown_timer = -0.0;
        assert_ne!(old, fields(&w));
        let old = fields(&w);
        w.bosses.boss_inventory[0]
            .damage_stats
            .full_health_lethal_hits += 1;
        assert_ne!(old, fields(&w));
        w.bosses.level_up_options[0] = Some(vec![
            PerkChoice::LimitBreakDamage {
                weapon_idx: 0,
                name: "A".into(),
            },
            PerkChoice::LimitBreakDamage {
                weapon_idx: 1,
                name: "B".into(),
            },
        ]);
        let old = fields(&w);
        w.bosses.level_up_options[0].as_mut().unwrap().swap(0, 1);
        assert_ne!(old, fields(&w));
    }
}
