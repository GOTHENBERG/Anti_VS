//! Original broad selector oracle, pure and headless; no changes to labels or draw commands.
use super::*;
use crate::ecs::components::combat::{Faction, Health, Resistances};
use crate::ecs::world::{MatchView, MobEntity, StructureEntity, World};

fn oracle_structure(world: &MatchView<'_>, cursor: Vec2) -> Option<usize> {
    world.structures.iter().position(|st| cursor.distance(st.pos) < st.radius + 18.0)
}
fn oracle_mob(world: &MatchView<'_>, cursor: Vec2) -> Option<usize> {
    let mut found=None;
    world.spatial_grid.any_nearby(cursor,28.0,|slot| {
        found=world.mobs.get(slot).filter(|row|cursor.distance(row.pos)<row.radius+12.0).map(|_|slot);
        found.is_some()
    });
    found
}
// Baseline build pins the current broad source rule; candidate routes this hook to the live pure picker.
fn actual_structure(world: &MatchView<'_>, cursor: Vec2) -> Option<usize> {
    first_structure_at(world,cursor)
}
fn actual_mob(world: &MatchView<'_>, cursor: Vec2) -> Option<usize> {
    first_mob_at(world,cursor)
}

#[test]
fn step5d_structure_hover_preserves_first_hit_and_strict_radius() {
    let mut world=World::seeded(33,true);
    world.structures.clear();
    world.mobs.clear();
    for (id, x, radius) in [(79,1500.0,20.0),(8,1520.0,5.0)] {
        world.structures.push(StructureEntity {
            id,pos:vec2(x,1500.0),health:Health::new(30.0),resistances:Resistances::default(),faction:Faction::Director,
            radius,structure_type:crate::content::structures::STRUCTURE_WALL,pulse_timer:0.0,spawn_timer:0.0,
            lifetime:5.0,max_lifetime:6.0,is_active:false,state_timer:0.0,
        });
    }
    for i in 0..256 {
        let mut mob=MobEntity::new_test(10_000-i,vec2(3000.0+(i%16) as f32,3500.0+(i/16) as f32),1);
        mob.radius=10.0;
        world.mobs.push(mob);
    }
    world.rebuild_spatial_grid();
    let view=world.match_view();
    for (x,want) in [(1519.0,Some(0)),(1537.0,Some(0)),(1538.0,Some(1)),(1543.0,None),(3000.0,None)] {
        let pos=vec2(x,1500.0);
        assert_eq!(oracle_structure(&view,pos),want);
        assert_eq!(actual_structure(&view,pos),want);
    }
    let mut found=0;
    for x in (2960..3060).step_by(2) {
        for y in (3460..3560).step_by(3) {
            let cursor=vec2(x as f32,y as f32);
            let want=oracle_mob(&view,cursor);
            found+=usize::from(want.is_some());
            assert_eq!(actual_mob(&view,cursor),want);
        }
    }
    assert!(found>0 && found<1_700);
    let _=view;
    // While a grid slot still exists but its projection row does not: do not dereference it.
    world.mobs.clear();
    assert_eq!(actual_mob(&world.match_view(),vec2(3008.0,3508.0)),None);
}
