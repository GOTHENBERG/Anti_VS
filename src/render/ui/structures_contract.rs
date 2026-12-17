//! Golden minimap categories and Director summaries independent of graphics/coordinates conversion.
use super::*;
use crate::content::structures::{STRUCTURE_ALTAR, STRUCTURE_OBELISK, STRUCTURE_WALL, is_altar_structure_type};
use crate::ecs::components::combat::{Faction,Health,Resistances};
use crate::ecs::structures::StructureTable;
use crate::ecs::world::StructureEntity;

#[derive(Debug, PartialEq, Eq)]
enum Mark { Altar, Wall, ActiveObelisk, DormantObelisk }
fn oracle_markers(st: &StructureTable) -> Vec<(Vec2,Mark)> {
    st.iter().filter_map(|r| {
        let mark=match r.structure_type {
            k if is_altar_structure_type(k) && r.health.is_alive()=>Mark::Altar,
            STRUCTURE_WALL if r.health.is_alive()=>Mark::Wall,
            STRUCTURE_OBELISK if r.is_active=>Mark::ActiveObelisk,
            STRUCTURE_OBELISK=>Mark::DormantObelisk,
            _=>return None,
        };
        Some((r.pos,mark))
    }).collect()
}
fn oracle_counts(st:&StructureTable)->(usize,usize,Option<usize>) {
    (st.iter().filter(|r|is_altar_structure_type(r.structure_type)&&r.health.is_alive()).count(),
     st.iter().filter(|r|r.structure_type==STRUCTURE_WALL&&r.health.is_alive()).count(),
     st.iter().find(|r|r.structure_type==STRUCTURE_OBELISK&&r.is_active).map(|r|r.id))
}
// Before the production seam exists, the hooks mirror the exact old row match.
fn actual_markers(st: &StructureTable) -> Vec<(Vec2,Mark)> {
    use super::minimap::StructureMarker::*;
    super::minimap::structure_markers(st).map(|(pos, marker)| (pos, match marker {
        Altar=>Mark::Altar, Wall=>Mark::Wall, ActiveObelisk=>Mark::ActiveObelisk, DormantObelisk=>Mark::DormantObelisk,
    })).collect()
}
fn actual_counts(st:&StructureTable)->(usize,usize,Option<usize>) {
    (count_live_structures(st,is_altar_structure_type), count_live_structures(st,|kind| kind==STRUCTURE_WALL),
     first_active_obelisk_slot(st).map(|slot|st.id[slot]))
}

#[test]
fn step5d_structure_visual_markers_and_counts_keep_source_order() {
    let mut st=StructureTable::new();
    let kinds=[(STRUCTURE_WALL,false,true),(STRUCTURE_ALTAR,true,false),(STRUCTURE_OBELISK,false,true),
        (STRUCTURE_ALTAR,false,false),(STRUCTURE_WALL,true,false),(STRUCTURE_OBELISK,false,false),
        (251,true,true),(STRUCTURE_OBELISK,true,true)];
    for (i,(structure_type,live,is_active)) in kinds.into_iter().enumerate() {
        st.push(StructureEntity {
            id:200-i,pos:vec2(i as f32,i as f32*2.0),health:Health::new(if live {55.0}else{0.0}),
            resistances:Resistances::default(),faction:Faction::Director,radius:1.0,structure_type,
            pulse_timer:0.0,spawn_timer:0.0,lifetime:5.0,max_lifetime:6.0,is_active,state_timer:0.0,
        });
    }
    assert_eq!(actual_counts(&st),oracle_counts(&st));
    assert_eq!(actual_counts(&st),(1,1,Some(198)));
    assert_eq!(actual_markers(&st),oracle_markers(&st));
    assert_eq!(actual_markers(&st),vec![(vec2(1.,2.),Mark::Altar),(vec2(2.,4.),Mark::ActiveObelisk),
        (vec2(4.,8.),Mark::Wall),(vec2(5.,10.),Mark::DormantObelisk),(vec2(7.,14.),Mark::ActiveObelisk)]);
    assert!(actual_markers(&StructureTable::new()).is_empty());
}
