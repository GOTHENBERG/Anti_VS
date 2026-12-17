//! Explicit geometry oracle; result bits are also consumed by the Director policy.
use super::*;
use crate::ecs::world::StructureEntity;

fn legacy(world: &World, raw: Vec2, wall: bool) -> bool {
    if !crate::core::is_map_position(raw) { return false; }
    let p = if wall { snap_to_build_grid(raw) } else { snap_altar_to_grid(raw) };
    if wall {
        if distance_sq_to_wall_aabb(world.bosses.boss_pos[0],p) < 18.0*18.0 { return false; }
    } else if p.x < ALTAR_HALF_EXTENT || p.y < ALTAR_HALF_EXTENT ||
        p.x > crate::core::MAP_WIDTH-ALTAR_HALF_EXTENT || p.y > crate::core::MAP_HEIGHT-ALTAR_HALF_EXTENT {
        return false;
    }
    for row in world.structures.iter() {
        if !row.health.is_alive() { continue; }
        let dx = (row.pos.x-p.x).abs();
        let dy = (row.pos.y-p.y).abs();
        let extent = match (wall,row.structure_type) {
            (false,STRUCTURE_WALL) => 70.0,
            (false,STRUCTURE_OBELISK) => 120.0,
            (false,kind) if is_altar_structure_type(kind) => 95.0,
            (false,_) => row.radius+ALTAR_HALF_EXTENT-5.0,
            (true,STRUCTURE_WALL) => 45.0,
            (true,STRUCTURE_OBELISK) => OBELISK_FOOTPRINT_HALF_EXTENT+WALL_RADIUS-5.0,
            (true,kind) if is_altar_structure_type(kind) => 70.0,
            (true,_) => {
                if distance_sq_to_wall_aabb(row.pos,p) < row.radius*row.radius { return false; }
                continue;
            }
        };
        if dx < extent && dy < extent { return false; }
    }
    true
}
#[test]
fn step5d_structure_placement_and_director_mask_keep_strict_boundaries() {
    let mut world=World::seeded(114,true);
    world.structures.clear();
    world.bosses.boss_pos[0]=Vec2::new(800.0,1200.0);
    for i in 0..1024 {
        let anchor=i%32;
        let pos = if i<25 {
            crate::ai::neural_net::DirectorBrainNet::altar_slot_position(i)
        } else {
            Vec2::new(950.0+(anchor as f32)*50.0,1500.0+((i/32) as f32)*50.0)
        };
        world.structures.push(StructureEntity {
            id: 400+i, pos,
            health: Health::new(if i%3==1 {0.0} else {160.0}),
            resistances: Resistances::default(), faction: Faction::Director,
            radius: 17.0+(i%6) as f32,
            structure_type: [STRUCTURE_WALL,STRUCTURE_OBELISK,STRUCTURE_ALTAR,STRUCTURE_TIER_ALTAR_BASE+5,251][i%5],
            pulse_timer: 1.0, spawn_timer: 2.0, lifetime: 3.0, max_lifetime: 4.0, is_active: i%2==0, state_timer: 5.0,
        });
    }
    let before=world.simulation_rng_preview();
    let mut coords=vec![Vec2::ZERO,Vec2::new(-1.0,60.0),Vec2::new(40.0,40.0),world.bosses.boss_pos[0],
                        Vec2::new(crate::core::MAP_WIDTH,crate::core::MAP_HEIGHT),Vec2::new(5000.0,7000.0)];
    for &pos in world.structures.pos.iter().take(240) {
        for x in [-120.0,-95.0,-70.0,-45.0,0.0,45.0,70.0,95.0,120.0] {
            coords.push(pos+Vec2::new(x,x*0.5));
        }
    }
    for pos in coords {
        assert_eq!(can_place_blood_altar(&world,pos),legacy(&world,pos,false),"altar {pos:?}");
        assert_eq!(can_place_wall(&world,pos),legacy(&world,pos,true),"wall {pos:?}");
    }
    let old: [bool;25]=std::array::from_fn(|i| legacy(&world,crate::ai::neural_net::DirectorBrainNet::altar_slot_position(i),false));
    assert!(old.contains(&true)&&old.contains(&false),"fixture needs both legal outcomes");
    assert_eq!(crate::ai::sensors::director_altar_slot_mask(&world),old);
    let observations=crate::ai::sensors::extract_director_observations(&world,0.0);
    assert_eq!(observations[138].to_bits(),(old.iter().filter(|&&ok|ok).count() as f32/25.0).to_bits());
    assert_eq!(world.simulation_rng_preview(),before);
}
