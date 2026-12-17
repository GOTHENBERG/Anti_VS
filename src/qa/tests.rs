use super::*;
use crate::content::{passives::ALL_PASSIVES, structures::*, weapons::EVOLUTION_RECIPES};
use Op::*;
use lab::*;
fn ticks(l: &mut Lab, n: usize) {
    for _ in 0..n {
        assert!(l.step(Vec2::ZERO, Vec2::X));
    }
}
fn act(l: &mut Lab, ops: &[Op]) {
    for &op in ops {
        l.run(op).unwrap_or_else(|m| panic!("{op:?} {m}"));
    }
}
#[test]
fn exact_admission() {
    for s in [
        "",
        "--qa=",
        "--smoke",
        "--qa --host",
        "--join --qa",
        "--qa --qa",
        "--qa --smoke foo",
        "--qa --profile p",
        "--train",
        "--qa --audit-balance",
        "--qa --connect",
    ] {
        assert!(admission(&s.split_whitespace().map(str::to_string).collect::<Vec<_>>()).is_none());
    }
    assert_eq!(admission(&["--qa".into()]), Some(false));
    assert_eq!(admission(&["--qa".into(), "--smoke".into()]), Some(true));
}
#[test]
fn every_tier_and_wave() {
    let mut l = Lab::new();
    act(&mut l, &[Count(-2)]);
    for t in 1..=18 {
        act(&mut l, &[Tier(t), Spawn]);
        assert_eq!(l.world.mobs.row(t as usize - 1).tier, t);
    }
    act(&mut l, &[Purge, ClearStructures, Tier(1), Wave]);
    ticks(&mut l, 21);
    assert_eq!(l.world.mobs.len(), 1);
    act(&mut l, &[Purge]);
    ticks(&mut l, 21);
    assert!(l.world.mobs.is_empty());
    act(&mut l, &[Tier(17), Count(3)]);
    assert!(l.run(Spawn).is_err());
}
#[test]
fn presets_and_collision() {
    let mut l = Lab::new();
    act(&mut l, &[Scene(1)]);
    assert_eq!(
        l.world
            .structures
            .iter()
            .filter(|s| s.structure_type == STRUCTURE_WALL)
            .count(),
        9
    );
    for _ in 0..20 {
        l.step(Vec2::X, Vec2::X);
    }
    assert!(l.tracked().x < CENTER.x + 90.);
    act(&mut l, &[Scene(2)]);
    for _ in 0..20 {
        l.step(Vec2::X, Vec2::X);
    }
    assert_eq!(l.tracked().x, MAP_WIDTH - 35.);
    act(&mut l, &[Scene(3)]);
    assert_eq!(l.world.mobs.len(), 18);
    act(&mut l, &[Scene(4)]);
    ticks(&mut l, 128);
    assert!(l.world.bosses.boss_health[1].is_alive());
    act(&mut l, &[Scene(5)]);
    assert_eq!(l.world.mobs.len(), 1000);
    act(&mut l, &[Scene(6)]);
    let mut tiers = l
        .world
        .structures
        .iter()
        .filter_map(|s| altar_tier_from_structure_type(s.structure_type))
        .collect::<Vec<_>>();
    tiers.sort_unstable();
    assert_eq!(tiers, (1..=16).collect::<Vec<_>>());
    act(&mut l, &[Fountain]);
    ticks(&mut l, 1);
    assert!(!l.world.mobs.is_empty());
}
#[test]
fn both_roles_and_team() {
    let mut l = Lab::new();
    act(&mut l, &[Dash]);
    ticks(&mut l, 1);
    assert!(l.world.bosses.boss_dash_cooldown[0] > 0.);
    act(&mut l, &[Refresh, Bot]);
    ticks(&mut l, 20);
    act(&mut l, &[Role]);
    assert!(!l.player());
    assert!(l.run(Dash).is_err());
    assert!(l.run(Bot).is_err());
    for _ in 0..7 {
        act(&mut l, &[AddBoss]);
    }
    assert!(l.run(AddBoss).is_err());
    ticks(&mut l, 5);
    act(&mut l, &[Target, FloorHp]);
    assert_eq!(l.world.bosses.boss_health[1].current, 1.);
    act(&mut l, &[Heal, Role]);
    assert!(l.player());
}
#[test]
fn structures_and_spending() {
    let mut l = Lab::new();
    act(&mut l, &[Souls(-1000)]);
    assert!(l.run(Squad(false)).is_err());
    act(&mut l, &[Souls(10000), Build(true, true)]);
    assert_eq!(l.world.directors.points[0], 10000. - WALL_COST);
    assert!(l.run(Build(true, false)).is_err());
    act(&mut l, &[Remove, Row, ClearStructures, Tier(17)]);
    assert!(l.run(Build(false, false)).is_err());
    l.mark = CENTER + vec2(750., 0.);
    act(&mut l, &[Tier(3), Build(false, true), Cycle]);
    ticks(&mut l, 1);
    assert!(l.run(Cycle).is_err());
    act(&mut l, &[Locate, Breach]);
    ticks(&mut l, 1);
    assert!(!l.world.mobs.is_empty());
    act(
        &mut l,
        &[
            Grade(0, false),
            Grade(1, false),
            Grade(2, false),
            Unlock,
            Squad(false),
        ],
    );
}
#[test]
fn repeatable_seed() {
    let mut l = Lab::new();
    let mut states = vec![];
    for _ in 0..2 {
        act(&mut l, &[Scene(3)]);
        ticks(&mut l, 25);
        states.push((
            l.world.simulation_rng_preview(),
            l.world.mobs.visible().positions().to_vec(),
            l.world.bosses.boss_health[0].current,
        ));
    }
    assert_eq!(states[0], states[1]);
    act(&mut l, &[Seed(1)]);
    ticks(&mut l, 25);
    assert_ne!(states[0].0, l.world.simulation_rng_preview());
}
#[test]
fn damage_and_effects() {
    let mut l = Lab::new();
    for k in 0..DAMAGE.len() {
        act(&mut l, &[Reset, Barrier, Shot(true)]);
        ticks(&mut l, 1);
        assert!(l.world.total_damage_dealt_to_boss > 0., "{k}");
        act(&mut l, &[Kind]);
    }
    act(&mut l, &[Reset, Barrier, Guard, Shot(true)]);
    ticks(&mut l, 1);
    assert_eq!(l.world.total_damage_dealt_to_boss, 0.);
    act(
        &mut l,
        &[Cure, Spawn, Shot(false), Drop(true), Drop(false), Poison],
    );
    for s in 0..=4 {
        act(&mut l, &[Status(s)]);
    }
    ticks(&mut l, 1);
    act(&mut l, &[ClearFx]);
    assert!(l.world.projectiles.is_empty() && l.world.gems.is_empty());
}
#[test]
fn every_recipe_and_passive() {
    let mut l = Lab::new();
    for (i, recipe) in EVOLUTION_RECIPES.iter().enumerate() {
        act(&mut l, &[Reset]);
        l.weapon = i;
        assert!(l.run(Evolve).is_err());
        while l.run(Upgrade).is_ok() {}
        act(&mut l, &[Partner, Learn, Evolve]);
        assert!(l.world.bosses.boss_inventory[0].has_weapon(recipe.evolved));
        for k in 0..=2 {
            act(&mut l, &[LimitBreak(k)]);
        }
        ticks(&mut l, 1);
    }
    for (i, p) in ALL_PASSIVES.iter().enumerate() {
        act(&mut l, &[Reset]);
        l.passive = i;
        act(&mut l, &[Learn]);
        assert!(l.world.bosses.boss_inventory[0].has_passive(*p));
    }
    act(&mut l, &[Reset, Level, Pick(0), Relic, Pick(0)]);
    assert!(l.run(Pick(0)).is_err());
}

#[test]
fn time_cap_and_boss_perks() {
    let mut l = Lab::new();
    act(&mut l, &[Cap, Attribute(0), Attribute(1), Attribute(2)]);
    assert_eq!(l.world.bosses.boss_health[0].max, 1360.);
    assert_eq!(l.world.bosses.boss_resistances[0].flat_armor, 8.);
    ticks(&mut l, 100);
    assert!(!l.step(Vec2::ZERO, Vec2::X));
    assert!(l.paused);
    assert!(l.run(Cap).is_err());
    act(&mut l, &[Reset]);
    assert_eq!(l.world.match_rules, MatchRules::default());
}
#[test]
fn initial_barrier_then_hit() {
    let mut l = Lab::new();
    act(&mut l, &[Shot(true)]);
    ticks(&mut l, 1);
    assert_eq!(l.world.bosses.boss_inventory[0].astral_cloak_charges, 2);
    assert_eq!(l.world.bosses.boss_health[0].current, 1200.);
    act(&mut l, &[Barrier, Shot(true)]);
    ticks(&mut l, 1);
    assert_eq!(l.world.bosses.boss_health[0].current, 1168.75);
}
#[test]
fn card_matches_normal_authority_and_keeps_qa_palette() {
    let mut l = Lab::new();
    let mut normal = Lab::new();
    act(&mut l, &[Role, Tier(16)]);
    act(&mut normal, &[Role, Tier(16)]);
    assert!(l.card(2, false).is_err());
    assert_eq!(l.world.directors.points[0], 30.);
    l.card(1, false).unwrap();
    normal.command(Command::SpawnSquad {
        director_id: normal.world.directors.row(0).id,
        tier: 1,
    });
    assert_eq!(
        l.world.mobs.visible().positions(),
        normal.world.mobs.visible().positions()
    );
    assert_eq!(
        l.world.simulation_rng_preview(),
        normal.world.simulation_rng_preview()
    );
    assert_eq!(l.world.directors.points[0], 15.);
    assert_eq!(l.world.directors.total_points_spent[0], 15.);
    assert_eq!(l.tier, 16);
    l.card(1, false).unwrap();
    assert!(l.card(1, false).is_err());
    assert_eq!(l.world.mobs.len(), 16);
    assert_eq!(l.world.directors.points[0], 0.);
    act(&mut l, &[Reset]);
    assert!(!l.player());
    assert!(l.change_page(3).is_err());
    l.change_page(2).unwrap();
    assert_eq!(l.world.directors.row(0).mob_page, 2);
    assert!(l.card(19, false).is_err());
    act(&mut l, &[Role]);
    assert!(l.card(1, false).is_err());
    assert!(l.change_page(2).is_err());
}

#[test]
fn paid_placement_revalidates_and_keeps_qa_mark() {
    let mut l = Lab::new();
    act(&mut l, &[Role, Souls(10000), Tier(15)]);
    let mark = l.mark;
    let p = CENTER + vec2(208., 104.);
    let cost = altar_cost(1);
    let before = l.world.directors.points[0];
    assert!(l.place(2, p).is_err(), "locked altar");
    assert!(l.place(17, p).is_err(), "no titan altar");
    assert!(
        l.place(1, CENTER - Vec2::X * 280.).is_err(),
        "occupied cell"
    );
    assert_eq!(l.world.directors.points[0], before);
    l.place(1, p).unwrap();
    assert_eq!(l.world.directors.points[0], before - cost);
    assert!(l.world.directors.row(0).altar_cooldown_for_tier(1) > 0.);
    assert!(l.place(1, CENTER + vec2(700., 70.)).is_err());
    assert_eq!(l.world.directors.points[0], before - cost);
    l.place(0, CENTER + vec2(450., 0.)).unwrap();
    assert_eq!(l.world.directors.points[0], before - cost - WALL_COST);
    assert_eq!(l.mark, mark);
    assert_eq!(l.tier, 15);
}

#[test]
fn hero_rules_and_pages() {
    let mut l = Lab::new();
    act(&mut l, &[Role, Souls(100000), Unlock]);
    l.change_page(2).unwrap();
    let budget = l.world.directors.points[0];
    l.card(17, false).unwrap();
    assert_eq!(l.world.mobs.len(), 1);
    assert!(l.world.directors.row(0).hero_cooldown > 0.);
    assert!(l.card(18, true).is_err());
    assert_eq!(
        l.world.directors.points[0],
        budget - get_squad_config(17).cost
    );
    act(&mut l, &[Refresh]);
    assert!(l.card(18, false).is_err());
}

#[test]
fn layout_reserves_hud_without_covering_map_cards_or_health() {
    for width in [
        640., 800., 960., 1024., 1180., 1280., 1366., 1600., 1920., 2560.,
    ] {
        for height in [360., 450., 540., 600., 720., 768., 900., 1080., 1440.] {
            for hidden in [false, true] {
                let v = panel::layout(vec2(width, height), hidden);
                let map = director::map(v);
                let scale = (v.w / 960.).min(v.h / 540.).min(1.);
                let center = v.x + v.w * 0.5;
                let cards = Rect::new(
                    center - 329.5 * scale,
                    height - 206. * scale,
                    659. * scale,
                    192. * scale,
                );
                let hp = Rect::new(
                    center - 280. * scale,
                    v.y + 14. * scale,
                    560. * scale,
                    110. * scale,
                );
                assert!(!map.overlaps(&cards) && !map.overlaps(&hp));
                for widget in [map, cards, hp] {
                    assert!(
                        widget.x >= v.x
                            && widget.y >= v.y
                            && widget.right() <= width
                            && widget.bottom() <= height
                    );
                }
            }
        }
    }
}
