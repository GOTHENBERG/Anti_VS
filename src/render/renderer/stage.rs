//! Painter's pass. Sorting never reorders simulation slots. Keys are fixed
//! ground contacts (including sampled travel), not bobs or the screen Y.
use super::*;
use crate::content::structures::*;
use crate::render::sprites::{
    LODGE_CONTACT, draw_mob_shadow, floor_light, foot_offset, mob_sprite_dimensions, paladin,
};
use std::cell::RefCell;

thread_local! {
    pub(super) static QUEUE: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Kind {
    Set,
    Actor,
    Player,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Entry {
    slot: usize,
    id: usize,
    foot: f32,
    kind: Kind,
}
impl Entry {
    pub(super) fn mob(slot: usize, mob: VisibleMobRef<'_>) -> Self {
        Self {
            slot,
            id: mob.id,
            foot: mob.pos.y + foot_offset(mob),
            kind: Kind::Actor,
        }
    }
}
fn order(queue: &mut [Entry]) {
    queue.sort_unstable_by(|a, b| {
        a.foot
            .total_cmp(&b.foot)
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.id.cmp(&b.id))
            .then_with(|| a.slot.cmp(&b.slot))
    });
}

fn visible(view: ViewBounds, pos: Vec2, kind: u8) -> bool {
    view.overlaps_radius(
        pos,
        if kind == STRUCTURE_OBELISK {
            230.
        } else {
            184.
        },
    )
}

fn visible_structure_slots(
    structures: &crate::ecs::structures::StructureTable,
    view: ViewBounds,
) -> impl Iterator<Item = usize> + '_ {
    structures.pos.iter().zip(structures.structure_type.iter()).enumerate()
        .filter_map(move |(slot, (&pos, &kind))| visible(view, pos, kind).then_some(slot))
}

fn structure_entries(
    structures: &crate::ecs::structures::StructureTable,
    view: ViewBounds,
) -> impl Iterator<Item = Entry> + '_ {
    visible_structure_slots(structures, view).map(move |slot| {
        let dy = match structures.structure_type[slot] {
            STRUCTURE_OBELISK => 109.,
            STRUCTURE_WALL => WALL_RADIUS - 2.,
            _ => LODGE_CONTACT,
        };
        Entry { slot, id: structures.id[slot], foot: structures.pos[slot].y + dy, kind: Kind::Set }
    })
}

pub(super) fn footprints(world: &MatchView<'_>, view: ViewBounds, time: f32) {
    let pestilence = world
        .directors
        .first()
        .is_some_and(|d| d.grade_pestilence > 0);
    let structures = world.structures;
    for slot in visible_structure_slots(structures, view) {
        let pos = structures.pos[slot];
        let Vec2 { x, y } = pos;
        let gold = Color::from_rgba(246, 184, 101, 83);
        match structures.structure_type[slot] {
            t if is_altar_structure_type(t) => {
                if pestilence {
                    let r = 160. + (time * 2.5).sin() * 6.;
                    draw_circle(x, y, r, Color::new(0.55, 0.1, 0.75, 0.12));
                    draw_circle_lines(x, y, r, 1.8, Color::new(0.75, 0.2, 0.95, 0.32));
                }
                // Preserve both measurements behind the whole cast. Muted
                // levels keep neighbouring rings from reading as portals.
                let rim = Color::from_rgba(246, 184, 101, 54);
                draw_circle_lines(x, y, 180., 1.4, rim);
                let h = ALTAR_HALF_EXTENT;
                draw_rectangle_lines(x - h, y - h, h * 2., h * 2., 1.4, rim);
                draw_ellipse(x, y + LODGE_CONTACT, 44., 11., 0., Color::new(0., 0., 0., 0.55));
            }
            STRUCTURE_WALL => {
                let h = WALL_RADIUS;
                draw_rectangle_lines(x - h, y - h, h * 2., h * 2., 1.5, gold);
                draw_ellipse(x, y + h - 2., h + 4., 8., 0., Color::new(0., 0., 0., 0.45));
            }
            STRUCTURE_OBELISK => {
                // Four understated corners retain the 300×300 construction
                // footprint. The physical radius is a separate quantity.
                for dx in [-1., 1.] {
                    for dy in [-1., 1.] {
                        let p = pos + vec2(dx, dy) * OBELISK_FOOTPRINT_HALF_EXTENT;
                        draw_line(p.x, p.y, p.x - dx * 22., p.y, 1.5, gold);
                        draw_line(p.x, p.y, p.x, p.y - dy * 22., 1.5, gold);
                    }
                }
                let ring = if structures.is_active[slot] {
                    Color::new(0.93, 0.61, 1., 0.8 + 0.13 * (time * 4.).sin())
                } else {
                    gold
                };
                // The central 75-unit disk is mostly hidden by the pipes.
                // Keep its edge marks as a quiet measurement, not a second halo.
                for sign in [-1., 1.] {
                    let u = sign * OBELISK_RADIUS;
                    draw_line(x + u, y - 5., x + u, y + 5., 1.5, gold);
                    draw_line(x - 5., y + u, x + 5., y + u, 1.5, gold);
                }
                draw_ellipse_lines(
                    x,
                    y + 103.,
                    138.,
                    39.,
                    0.,
                    if structures.is_active[slot] { 2.6 } else { 1.3 },
                    ring,
                );
                draw_ellipse(x, y + 109., 87., 15., 0., Color::new(0., 0., 0., 0.56));
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    queue: &mut Vec<Entry>,
    frame: &RenderFrame<'_>,
    fonts: &GameFonts,
    textures: &GameTextures,
    players: &Players,
    view: ViewBounds,
    time: f32,
    zoom: f32,
) {
    let world = &frame.state;
    let hits = frame.mob_hits;
    let boss_pos = players[0].at;

    // A single soft pool per 72-unit cell. Quantisation is only for occupancy;
    // lamp centre tracks the actor. The bitset wraps beyond a 9,216-unit span.
    let mut lamps = [0u128; 128];
    let tiers = world.mobs.tiers();
    let positions = world.mobs.positions();
    for e in queue.iter() {
        if !matches!(tiers[e.slot], 3 | 6 | 8 | 11 | 12 | 14 | 16 | 17 | 18) {
            continue;
        }
        let pos = positions[e.slot];
        let row = &mut lamps[(pos.y / 72.) as usize & 127];
        let bit = 1u128 << ((pos.x / 72.) as usize & 127);
        if *row & bit != 0 {
            continue;
        }
        *row |= bit;
        let (w, h) = mob_sprite_dimensions(world.mobs.row(e.slot));
        floor_light(
            textures,
            pos + vec2(0., h * 0.09),
            vec2((w * 2.7).max(99.), (h * 2.).max(76.)),
            0.25,
        );
    }
    for e in queue.iter() {
        draw_mob_shadow(world.mobs.row(e.slot), textures);
    }
    queue.extend(structure_entries(world.structures, view));
    for slot in 0..world.bosses.len() {
        let p = world.bosses.row(slot);
        if !p.boss_health.is_alive() || (slot != 0 && !view.overlaps_radius(players[slot].at, 72.)) {
            continue;
        }
        paladin::boss_floor(players[slot].at, time);
        queue.push(Entry {
            slot,
            id: usize::from(p.id),
            foot: players[slot].at.y + 17.,
            kind: Kind::Player,
        });
    }
    order(queue);
    let mut accents = Accents::default();
    let mut highlights = 0;
    for e in queue.iter() {
        match e.kind {
            Kind::Actor => {
                let m = world.mobs.row(e.slot);
                let mut pose = hits.map(|h| h.borrow_mut().observe(m)).unwrap_or_default();
                if pose.glint > 0. && m.vel.x.abs() <= 0.1 {
                    pose.facing = if boss_pos.x < m.pos.x { -1. } else { 1. };
                }
                if pose.contact && pose.glint > 0. {
                    if highlights >= 16 {
                        pose.glint = 0.;
                    } else {
                        highlights += 1;
                    }
                }
                draw_mob_sprite(m, time, textures, boss_pos, pose);
                if pose.glint > 0. {
                    let (w, h) = mob_sprite_dimensions(m);
                    accents.queue(m.pos, vec2(w, h), pose, zoom);
                }
            }
            Kind::Set => {
                let s = world.structures.row(e.slot);
                match s.structure_type {
                    t if is_altar_structure_type(t) => draw_blood_altar(
                        s.pos,
                        altar_tier_from_structure_type(t).unwrap_or(1),
                        textures,
                        frame.effects.lodge_opening(s.pos),
                    ),
                    STRUCTURE_OBELISK => draw_obelisk(s.pos, s.is_active, textures),
                    STRUCTURE_WALL => {
                        let hp = Meter::observe(
                            hits,
                            MeterId::Structure(s.id, s.structure_type),
                            s.health.current,
                            s.health.max,
                        );
                        draw_wall(s.pos, hp, s.lifetime, s.max_lifetime, textures);
                    }
                    _ => {}
                }
            }
            Kind::Player => {
                let p = world.bosses.row(e.slot);
                // The focus can be off camera for the Director. Don't play
                // old damage when a player returns from outside the view.
                let brace = hits
                    .filter(|_| view.overlaps_radius(players[e.slot].at, 72.))
                    .map(|h| h.borrow_mut().brace(p))
                    .unwrap_or_default();
                paladin::boss_body(
                    players[e.slot].at,
                    &players[e.slot].pose,
                    p.boss_invulnerable_timer > 0.,
                    p.boss_skin,
                    textures,
                    brace,
                    zoom,
                );
            }
        }
    }
    accents.draw();
    let actors = queue
        .iter()
        .filter(|e| e.kind == Kind::Actor)
        .map(|e| world.mobs.row(e.slot));
    draw_details(actors, time, textures, fonts, boss_pos, zoom, hits);
}

pub(super) fn captions(frame: &RenderFrame<'_>, view: ViewBounds, fonts: &GameFonts, zoom: f32) {
    let scale = (1. / zoom).clamp(1., 2.25);
    let structures = frame.state.structures;
    for slot in visible_structure_slots(structures, view) {
        let s = structures.row(slot);
        let hp = || {
            Meter::observe(
                frame.mob_hits,
                MeterId::Structure(s.id, s.structure_type),
                s.health.current,
                s.health.max,
            )
        };
        let x = s.pos.x;
        let y = s.pos.y;
        if let Some(t) = altar_tier_from_structure_type(s.structure_type) {
            let label = ALTAR_TIER_LABELS[usize::from(t - 1)];
            let size = 12. * scale;
            let width = fonts.measure_heading(label, size).width;
            draw_rectangle(
                x - width * 0.5 - 3. * scale,
                y - 80. - size,
                width + 6. * scale,
                size + 2. * scale,
                Color::from_rgba(22, 15, 32, 196),
            );
            fonts.draw_heading(
                label,
                x - width * 0.5,
                y - 80.,
                size,
                Color::from_hex(0xffdf99),
            );
            hp().draw(
                Rect::new(x - 31., y - 75., 62., 4.),
                Color::from_hex(0xf4c77b),
            );
        } else if s.structure_type == STRUCTURE_OBELISK && s.is_active {
            let t = s.state_timer.max(0.);
            let label = if t >= 60. {
                format!("ПРОРЫВ: {}:{:02}", (t / 60.) as u32, (t % 60.) as u32)
            } else {
                format!("ПРОРЫВ: {t:.1}с")
            };
            let size = 12. * scale;
            let width = fonts.measure_text(&label, size).width;
            draw_rectangle(
                x - width * 0.5 - 5.,
                y - 148. - size,
                width + 10.,
                size + 7.,
                Color::from_rgba(22, 15, 32, 202),
            );
            fonts.draw_text(
                &label,
                x - width * 0.5,
                y - 146.,
                size,
                Color::from_hex(0xeac494),
            );
            hp().draw(
                Rect::new(x - 55., y - 137., 110., 5.),
                Color::from_hex(0xcc8df8),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ties_follow_identity_not_soa_or_append_order() {
        let actor = |slot, id, foot| Entry {
            slot,
            id,
            foot,
            kind: Kind::Actor,
        };
        let mut q = [
            actor(1, 9, 55.),
            actor(0, 3, 55.),
            actor(2, 6, 52.),
            Entry {
                kind: Kind::Player,
                ..actor(3, 1, 55.)
            },
        ];
        order(&mut q);
        assert_eq!(q.map(|e| e.id), [6, 3, 9, 1]);
        q.reverse();
        order(&mut q);
        assert_eq!(q.map(|e| e.id), [6, 3, 9, 1]);
    }
    #[test]
    fn structure_stage_keeps_marker_bounds_and_depth_ties() {
        use crate::ecs::components::combat::{Faction, Health};
        use crate::ecs::world::{StructureEntity, World};
        let mut state = World::seeded(176, true);
        state.structures.clear();
        let view = ViewBounds { min: vec2(1000., 1000.), max: vec2(1100., 1100.) };
        // Footprints/captions use storage order; bodies are sorted by contact then ID.
        for (slot, (x, y, kind)) in [(816., 1040., STRUCTURE_WALL),
            (770., 1040., STRUCTURE_OBELISK), (769., 1040., STRUCTURE_OBELISK),
            (815., 1040., STRUCTURE_WALL), (1050., 1001., STRUCTURE_WALL),
            (1050., 1001., STRUCTURE_WALL)].into_iter().enumerate() {
            state.structures.push(StructureEntity {
                id: 100 - slot, pos: vec2(x, y), radius: 1., structure_type: kind,
                health: Health::new(100.), faction: Faction::Director, resistances: Default::default(),
                pulse_timer: 0., spawn_timer: 0., lifetime: 1., max_lifetime: 1.,
                is_active: slot != 1, state_timer: 0.,
            });
        }
        let structures = state.match_view().structures;
        let mut old_rows = 0;
        let expected: Vec<_> = structures.iter().enumerate().filter_map(|(slot, row)| {
            old_rows += 1;
            visible(view, row.pos, row.structure_type).then_some(slot)
        }).collect();
        assert_eq!(old_rows, 6);
        assert_eq!(expected, [0, 1, 4, 5]);
        let mut painter: Vec<_> = expected.iter().map(|&slot| {
            let row = structures.row(slot);
            let dy = if row.structure_type == STRUCTURE_OBELISK { 109. } else { WALL_RADIUS - 2. };
            Entry { slot, id: row.id, foot: row.pos.y + dy, kind: Kind::Set }
        }).collect();
        order(&mut painter);
        assert_eq!(painter.iter().map(|e| e.slot).collect::<Vec<_>>(), [5, 4, 0, 1]);
        let mut caption_rows = 0;
        let actual: Vec<_> = visible_structure_slots(structures, view).map(|slot| {
            caption_rows += 1;
            slot
        }).collect();
        assert_eq!(actual, expected);
        assert_eq!(caption_rows, 4);
        let mut actual: Vec<_> = structure_entries(structures, view).collect();
        order(&mut actual);
        let signature = |items: Vec<Entry>| items.into_iter()
            .map(|e| (e.slot, e.id, e.foot.to_bits(), e.kind)).collect::<Vec<_>>();
        assert_eq!(signature(actual), signature(painter));
    }

    #[test]
    #[ignore = "release CPU microbenchmark, not FPS"]
    fn depth_probe() {
        let mut q = Vec::new();
        for n in [128, 1024, 5000, 20000] {
            let mut samples = Vec::new();
            for i in 0..110 {
                q.clear();
                q.extend((0..n).map(|slot| Entry {
                    slot,
                    id: slot,
                    foot: ((slot * 13973 + i * 37) % 1739) as f32,
                    kind: Kind::Actor,
                }));
                let now = std::time::Instant::now();
                order(std::hint::black_box(&mut q));
                std::hint::black_box(&q);
                samples.push(now.elapsed().as_nanos());
            }
            samples.sort_unstable();
            println!(
                "sort-only {n}: p50 {} ns, p95 {} ns",
                samples[55], samples[104]
            );
        }
    }
}
