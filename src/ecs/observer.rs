//! Feature-gated typed logical-state audit; no player save or V1 data is used.
mod boss_fields;
mod combat_fields;
mod command_fields;
mod environment;
mod model_fields;
mod trace_sink;
mod effect_probe;
pub(crate) use effect_probe::write_effect_probe;
use std::collections::{HashMap, HashSet};
use std::fs::OpenOptions;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::Path;

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::core::random::{Pcg32, game_rng_state};
use crate::ecs::components::combat::{DamageTarget, DamageType, Faction};
use crate::ecs::world::World;
use crate::protocol::commands::Command;

const SCHEMA: &str = "anti-vs-s00.3/logical-observer-p2-rle1";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum Barrier {
    Initial, BeforeTick, DecisionsDone, SkillsDone, MovementDone, CombatDone, RevivesDone, TickCommitted,
    BeforeCommand, CommandCommitted,
}

impl Barrier {
    fn tag(self) -> u8 {
        match self {
            Self::Initial => 0, Self::BeforeTick => 1, Self::DecisionsDone => 2, Self::SkillsDone => 3,
            Self::MovementDone => 4, Self::CombatDone => 5, Self::RevivesDone => 6, Self::TickCommitted => 7,
            Self::BeforeCommand => 8, Self::CommandCommitted => 9,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
enum Atom {
    Bool(bool), U8(u8), U32(u32), U64(u64), F32Bits(u32), Text(String),
    /// Sparse lossless derived array run, indexed in the exact logical lane.
    BitRun { start: u64, len: u64, bits: u32 },
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct Field { path: String, value: Atom }
#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
struct Frame {
    schema: String, tick: u32, barrier: Barrier, digest: String, fields: Vec<Field>,
    derived_digest: String, derived_fields: Vec<Field>,
    visual_digest: String, visual_fields: Vec<Field>,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
struct Difference {
    frame_index: u64,
    before_tick: Option<u32>, before_barrier: Option<Barrier>,
    after_tick: Option<u32>, after_barrier: Option<Barrier>,
    field_index: Option<u64>,
    before: Option<Field>, after: Option<Field>,
    kind: &'static str,
}

#[derive(Default)]
struct Fields(Vec<Field>);

impl Fields {
    fn put(&mut self, path: impl Into<String>, value: Atom) {
        self.0.push(Field { path: path.into(), value });
    }
    fn text(&mut self, path: impl Into<String>, value: &str) { self.put(path, Atom::Text(value.to_owned())); }
    fn flag(&mut self, path: impl Into<String>, value: bool) { self.put(path, Atom::Bool(value)); }
    fn u8(&mut self, path: impl Into<String>, value: u8) { self.put(path, Atom::U8(value)); }
    fn u32(&mut self, path: impl Into<String>, value: u32) { self.put(path, Atom::U32(value)); }
    fn u64(&mut self, path: impl Into<String>, value: u64) { self.put(path, Atom::U64(value)); }
    fn index(&mut self, path: impl Into<String>, value: usize) {
        self.u64(path, u64::try_from(value).expect("portable observer index"));
    }
    fn bits(&mut self, path: impl Into<String>, value: f32) { self.put(path, Atom::F32Bits(value.to_bits())); }
    fn vec2(&mut self, prefix: &str, value: Vec2) {
        self.bits(format!("{prefix}.x"), value.x);
        self.bits(format!("{prefix}.y"), value.y);
    }
    fn maybe_u8(&mut self, prefix: &str, value: Option<u8>) {
        self.flag(format!("{prefix}.present"), value.is_some());
        if let Some(value) = value { self.u8(format!("{prefix}.value"), value); }
    }
    fn maybe_index(&mut self, prefix: &str, value: Option<usize>) {
        self.flag(format!("{prefix}.present"), value.is_some());
        if let Some(value) = value { self.index(format!("{prefix}.value"), value); }
    }
    fn maybe_str(&mut self, prefix: &str, value: Option<&str>) {
        self.flag(format!("{prefix}.present"), value.is_some());
        if let Some(value) = value { self.put(format!("{prefix}.value"), Atom::Text(value.to_owned())); }
    }
    fn contributors(&mut self, name: &str, map: &HashMap<usize, HashSet<u8>>) {
        self.index(format!("{name}.count"), map.len());
        let mut ordered: Vec<_> = map.iter().collect();
        ordered.sort_unstable_by_key(|(id, _)| **id);
        for (&id, owners) in ordered {
            self.index(format!("{name}[{id}].count"), owners.len());
            let mut owners: Vec<_> = owners.iter().copied().collect();
            owners.sort_unstable();
            for (slot, owner) in owners.into_iter().enumerate() {
                self.u8(format!("{name}[{id}][{slot}]"), owner);
            }
        }
    }
}

fn damage_tag(kind: DamageType) -> u8 {
    match kind {
        DamageType::Physical => 0, DamageType::Fire => 1, DamageType::Ice => 2,
        DamageType::Poison => 3, DamageType::Holy => 4, DamageType::True => 5,
    }
}
fn faction_tag(kind: Faction) -> u8 {
    match kind { Faction::Boss => 0, Faction::Director => 1, Faction::Neutral => 2 }
}

/// JSON is a readable envelope. This explicit typed stream, not serde map order,
/// is the digest input. Counts and indexing are fixed-width, with no native-memory casts.
fn domain_digest(domain: &str, tick: u32, barrier: Barrier, fields: &[Field]) -> String {
    fn text(bytes: &mut Vec<u8>, s: &str) {
        bytes.extend_from_slice(&u64::try_from(s.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(s.as_bytes());
    }
    let mut bytes = Vec::new();
    text(&mut bytes, SCHEMA);
    text(&mut bytes, domain);
    bytes.extend_from_slice(&tick.to_le_bytes());
    bytes.push(barrier.tag());
    bytes.extend_from_slice(&u64::try_from(fields.len()).unwrap().to_le_bytes());
    for Field { path, value } in fields {
        text(&mut bytes, path);
        match value {
            Atom::Bool(x) => bytes.extend([0, u8::from(*x)]),
            Atom::U8(x) => bytes.extend([1, *x]),
            Atom::U32(x) => { bytes.push(2); bytes.extend_from_slice(&x.to_le_bytes()); }
            Atom::U64(x) => { bytes.push(3); bytes.extend_from_slice(&x.to_le_bytes()); }
            Atom::F32Bits(x) => { bytes.push(4); bytes.extend_from_slice(&x.to_le_bytes()); }
            Atom::Text(x) => { bytes.push(5); text(&mut bytes, x); }
            Atom::BitRun { start, len, bits } => {
                bytes.push(6);
                bytes.extend_from_slice(&start.to_le_bytes());
                bytes.extend_from_slice(&len.to_le_bytes());
                bytes.extend_from_slice(&bits.to_le_bytes());
            }
        }
    }
    crate::ai::content_hash_hex(&bytes)
}

impl Frame {
    fn capture(world: &World, barrier: Barrier, rng: Pcg32) -> Self {
        Self::capture_context(world, barrier, rng, None)
    }

    fn capture_context(world: &World, barrier: Barrier, rng: Pcg32, command: Option<(u64, &Command)>) -> Self {
        let mut out = Fields::default();
        let (state, increment) = rng.observer_parts();
        out.u64("rng.state", state);
        out.u64("rng.increment", increment);
        out.u32("world.tick", world.simulation_tick);
        out.bits("world.game_time", world.game_time);
        out.u32("rules.cap_ticks", world.match_rules.cap_ticks());
        out.flag("world.mode.headless", world.is_headless);
        out.flag("world.paused", world.is_network_paused);
        out.maybe_str("world.pause_initiator", world.pause_initiator.as_deref());
        out.index("ids.next_entity", world.next_entity_id);
        let (next_reward, used) = world.observer_gem_allocator();
        out.index("ids.next_reward_gem", next_reward);
        out.index("ids.used_gems.count", used.len());
        let mut ordered: Vec<_> = used.iter().copied().collect();
        ordered.sort_unstable();
        for (slot, id) in ordered.into_iter().enumerate() { out.index(format!("ids.used_gems[{slot}]"), id); }
        out.bits("world.damage_to_boss_total", world.total_damage_dealt_to_boss);
        out.index("world.destroyed_altars", world.boss_altars_destroyed_total);
        out.index("world.deactivated_obelisks", world.boss_obelisks_deactivated_total);
        out.bits("world.soul_link_tension", world.soul_link_tension);
        out.bits("world.obelisk_cycle_timer", world.obelisk_cycle_timer);
        out.contributors("world.obelisk_contributors", &world.obelisk_contributors);
        out.contributors("world.structure_contributors", &world.structure_contributors);

        model_fields::capture(&mut out, world.boss_model.as_ref());
        boss_fields::capture(&mut out, &world.bosses);
        combat_fields::record(&mut out, world);
        environment::capture(&mut out, world);
        if let Some((ordinal, cmd)) = command { command_fields::capture(&mut out, ordinal, cmd); }

        out.index("damage_fifo.count", world.damage_queue.len());
        for (slot, packet) in world.damage_queue.iter().enumerate() {
            let p = format!("damage_fifo[{slot}]");
            out.maybe_index(&format!("{p}.source"), packet.source_id);
            out.maybe_u8(&format!("{p}.owner"), packet.owner_boss_id);
            match packet.target {
                DamageTarget::Boss => out.u8(format!("{p}.target.kind"), 0),
                DamageTarget::Mob { index, id } => {
                    out.u8(format!("{p}.target.kind"), 1);
                    out.index(format!("{p}.target.id"), id);
                    out.index(format!("{p}.target.phase_slot"), index);
                }
                DamageTarget::Structure { id } => {
                    out.u8(format!("{p}.target.kind"), 2);
                    out.index(format!("{p}.target.id"), id);
                }
            }
            out.bits(format!("{p}.amount"), packet.amount);
            out.u8(format!("{p}.type"), damage_tag(packet.damage_type));
            out.bits(format!("{p}.armor_penetration"), packet.armor_penetration);
        }

        let crate::ecs::world::TickScratch {
            prev_mob_positions: _, homing_mobs: _, divinity_mobs: _, combat: _, skills: _, damage_drains,
        } = &world.scratch;
        // Created by Skills and drained in Combat; despite its container name this
        // queue is authoritative across barriers, unlike stage-local workspace.
        out.index("damage_drains.count", damage_drains.len());
        for (slot, drain) in damage_drains.iter().enumerate() {
            let crate::ecs::world::QueuedDamageDrain { packets, owner, ratio, cap, healing } = drain;
            let p = format!("damage_drains[{slot}]");
            out.index(format!("{p}.packets.start"), packets.start);
            out.index(format!("{p}.packets.end"), packets.end);
            out.u8(format!("{p}.owner"), *owner);
            out.bits(format!("{p}.ratio"), *ratio);
            out.bits(format!("{p}.cap"), *cap);
            out.bits(format!("{p}.healing"), *healing);
        }
        let tick = world.simulation_tick;
        let fields = out.0;
        let mut derived = Fields::default();
        environment::capture_derived(&mut derived, world);
        let mut visual = Fields::default();
        environment::capture_presentation(&mut visual, world);
        visual.index("visual.replicated_arcs.count", world.lightning_arcs().len());
        for (slot, &(a, b, lifetime)) in world.lightning_arcs().iter().enumerate() {
            let p = format!("visual.replicated_arcs[{slot}]");
            visual.vec2(&format!("{p}.from"), a);
            visual.vec2(&format!("{p}.to"), b);
            visual.bits(format!("{p}.lifetime"), lifetime);
        }
        Self {
            schema: SCHEMA.to_owned(), tick, barrier, digest: domain_digest("logical", tick, barrier, &fields),
            fields, derived_digest: domain_digest("derived", tick, barrier, &derived.0), derived_fields: derived.0,
            visual_digest: domain_digest("visual", tick, barrier, &visual.0), visual_fields: visual.0,
        }
    }

    fn validate(&self) -> io::Result<()> {
        if self.schema == SCHEMA
            && self.digest == domain_digest("logical", self.tick, self.barrier, &self.fields)
            && self.derived_digest == domain_digest("derived", self.tick, self.barrier, &self.derived_fields)
            && self.visual_digest == domain_digest("visual", self.tick, self.barrier, &self.visual_fields) {
            Ok(())
        } else {
            Err(io::Error::new(io::ErrorKind::InvalidData, "observer schema or digest mismatch"))
        }
    }
}

fn first_difference(frame_index: u64, before: Option<&Frame>, after: Option<&Frame>) -> Option<Difference> {
    let record = |kind, field_index, old: Option<&Field>, new: Option<&Field>| Difference {
        frame_index,
        before_tick: before.map(|f| f.tick), before_barrier: before.map(|f| f.barrier),
        after_tick: after.map(|f| f.tick), after_barrier: after.map(|f| f.barrier),
        kind, field_index, before: old.cloned(), after: new.cloned(),
    };
    match (before, after) {
        (None, None) => None,
        (Some(a), Some(b)) if a.tick == b.tick && a.barrier == b.barrier => {
            [
                ("field", &a.fields, &b.fields),
                ("derived_field", &a.derived_fields, &b.derived_fields),
                ("visual_field", &a.visual_fields, &b.visual_fields),
            ].into_iter().find_map(|(domain, old, new)| {
                (0..old.len().max(new.len())).find_map(|i| {
                    let a = old.get(i);
                    let b = new.get(i);
                    (a != b).then(|| record(domain, Some(i as u64), a, b))
                })
            })
        }
        _ => Some(record("missing_frame_or_different_barrier", None, None, None)),
    }
}

pub(crate) struct Observer<W: Write> { writer: W, error: Option<io::Error> }

impl Observer<BufWriter<std::fs::File>> {
    pub(crate) fn create(path: &Path) -> io::Result<Self> {
        let f = OpenOptions::new().write(true).create_new(true).open(path)?;
        Ok(Self { writer: BufWriter::new(f), error: None })
    }
}

impl<W: Write> Observer<W> {
    fn observe(&mut self, world: &World, barrier: Barrier, rng: Pcg32, command: Option<(u64, &Command)>) {
        if self.error.is_none() {
            let frame = Frame::capture_context(world, barrier, rng, command);
            self.error = serde_json::to_writer(&mut self.writer, &frame)
                .map_err(io::Error::other).and_then(|()| self.writer.write_all(b"\n")).err();
        }
    }
    pub(crate) fn stored(&mut self, world: &World, barrier: Barrier) {
        self.observe(world, barrier, world.observer_stored_rng(), None);
    }
    pub(crate) fn active(&mut self, world: &World, barrier: Barrier) {
        self.observe(world, barrier, game_rng_state(), None);
    }
    pub(crate) fn command(&mut self, world: &World, barrier: Barrier, ordinal: usize, command: &Command) {
        self.observe(world, barrier, world.observer_stored_rng(), Some((ordinal as u64, command)));
    }
    pub(crate) fn finish(mut self) -> io::Result<()> {
        if let Some(error) = self.error { return Err(error); }
        self.writer.flush()
    }
}

pub(crate) type FileObserver = Observer<BufWriter<std::fs::File>>;

pub(crate) fn compare_files(before: &Path, after: &Path, mut out: impl Write) -> io::Result<bool> {
    fn frame(line: Option<Result<String, io::Error>>) -> io::Result<Option<Frame>> {
        let result: Option<Frame> = line.transpose()?.map(|s| serde_json::from_str(&s)).transpose()
            .map_err(io::Error::other)?;
        if let Some(f) = &result { f.validate()?; }
        Ok(result)
    }
    let mut a = BufReader::new(std::fs::File::open(before)?).lines();
    let mut b = BufReader::new(std::fs::File::open(after)?).lines();
    for i in 0.. {
        let old = frame(a.next())?;
        let new = frame(b.next())?;
        if old.is_none() && new.is_none() {
            if i == 0 { return Err(io::Error::new(io::ErrorKind::InvalidData, "empty observer trace")); }
            writeln!(out, "{{\"equal\":true,\"frames\":{i}}}")?;
            return Ok(true);
        }
        if let Some(diff) = first_difference(i, old.as_ref(), new.as_ref()) {
            serde_json::to_writer(&mut out, &diff).map_err(io::Error::other)?;
            writeln!(out)?;
            return Ok(false);
        }
    }
    unreachable!("finite observer file")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::components::combat::DamagePacket;
    use crate::ecs::world::{MobEntity, ProjectileEntity};
    use crate::protocol::snapshot::WorldSnapshot;

    fn snapshot(world: &World) -> Frame { Frame::capture(world, Barrier::Initial, world.observer_stored_rng()) }
    fn wire(world: &World) -> Vec<u8> {
        postcard::to_allocvec(&WorldSnapshot::from_frame(&world.replication_frame(), 0)).unwrap()
    }
    fn changed(before: Frame, after: Frame, path: &str) {
        assert_ne!(before.digest, after.digest);
        let diff = first_difference(0, Some(&before), Some(&after)).expect("logical change required");
        assert_eq!(diff.before.unwrap().path, path);
        assert_eq!(diff.after.unwrap().path, path);
    }
    fn shot() -> ProjectileEntity {
        ProjectileEntity {
            id: 110, pos: Vec2::splat(1000.0), prev_pos: Vec2::splat(1000.0), vel: Vec2::X,
            radius: 5.0, damage: 10.0, damage_type: DamageType::Physical, armor_penetration: 0.0,
            pierce: 1, lifetime: 1.0, faction: Faction::Director, owner_boss_id: None,
            homing_strength: 0.0, source_weapon: None,
        }
    }

    #[test]
    fn hidden_pierce_changes_observer_not_v1() {
        let mut world = World::seeded(13, true);
        world.projectiles.push(shot());
        let (old, old_wire) = (snapshot(&world), wire(&world));
        world.projectiles.pierce[0] = 2;
        assert_eq!(wire(&world), old_wire);
        changed(old, snapshot(&world), "projectiles[0].pierce");
    }
    #[test]
    fn hidden_status_owner_changes_observer_not_v1() {
        let mut world = World::seeded(13, true);
        world.mobs.push(MobEntity::new_test(11, Vec2::splat(1000.0), 1));
        world.mobs.row_mut(0).status.apply_burn_from(3.0, 8.0, Some(1));
        let (old, old_wire) = (snapshot(&world), wire(&world));
        world.mobs.row_mut(0).status.burn_timer = 0.0;
        world.mobs.row_mut(0).status.apply_burn_from(3.0, 8.0, Some(2));
        assert_eq!(wire(&world), old_wire);
        changed(old, snapshot(&world), "mobs[0].burn.owner.value");
    }
    #[test]
    fn same_priority_damage_packets_are_ordered_not_sorted() {
        let mut world = World::seeded(13, true);
        world.damage_queue.push(DamagePacket::boss(Some(42), 2.0, DamageType::Fire, 0.0));
        world.damage_queue.push(DamagePacket::boss(Some(17), 2.0, DamageType::Fire, 0.0));
        let old = snapshot(&world);
        world.damage_queue.swap(0, 1);
        changed(old, snapshot(&world), "damage_fifo[0].source.value");
    }
    #[test]
    fn present_empty_perk_offer_is_not_the_missing_offer() {
        let mut world = World::seeded(13, true);
        assert!(world.bosses.level_up_options[0].is_none());
        let old = snapshot(&world);
        world.bosses.level_up_options[0] = Some(Vec::new());
        changed(old, snapshot(&world), "bosses[0].perk.offer.present");
    }
    #[test]
    fn active_rng_uses_working_pcg_without_advancing_it_and_commit_matches() {
        let mut world = World::seeded(13, true);
        let old = world.observer_stored_rng().observer_parts();
        let mut updated = None;
        world.run_authoritative(|w| {
            assert_eq!(w.observer_stored_rng().observer_parts(), old);
            assert_eq!(game_rng_state().observer_parts(), old);
            let _ = crate::core::rand::u32(0..64);
            updated = Some(game_rng_state().observer_parts());
            let active = Frame::capture(w, Barrier::CombatDone, game_rng_state());
            let p = updated.unwrap();
            assert_eq!(active.fields[0].value, Atom::U64(p.0));
            assert_eq!(active.fields[1].value, Atom::U64(p.1));
            assert_eq!(game_rng_state().observer_parts(), p);
        });
        let actual = world.observer_stored_rng().observer_parts();
        assert_eq!(actual, updated.unwrap());
        assert_ne!(actual.0, old.0);
        assert_eq!(actual.1, old.1);
    }
    #[test]
    fn sets_are_canonical_but_float_sign_and_nan_bits_are_not_normalized() {
        let mut a = World::seeded(13, true);
        let mut b = World::seeded(13, true);
        for (id, owners) in [(31, [4, 2]), (1, [6, 5])] {
            a.obelisk_contributors.insert(id, HashSet::from(owners));
        }
        for (id, owners) in [(1, [5, 6]), (31, [2, 4])] {
            b.obelisk_contributors.insert(id, HashSet::from(owners));
        }
        assert_eq!(snapshot(&a), snapshot(&b));
        a.game_time = 0.0;
        b.game_time = -0.0;
        changed(snapshot(&a), snapshot(&b), "world.game_time");
        a.game_time = f32::from_bits(0x7fc0_0001);
        b.game_time = f32::from_bits(0x7fc0_0021);
        changed(snapshot(&a), snapshot(&b), "world.game_time");
    }
}


// P2 integration contracts live here to keep the collector's production boundary read-only.
#[cfg(test)]
mod p2_contract_tests {
    use super::*;
    use crate::ecs::components::combat::{DamagePacket, Health};
    use crate::ecs::systems::tick::step_match_with_presentation;
    use crate::ecs::world::MobEntity;
    use crate::presentation::{NoPresentation, PresentationEvent, PresentationSink};

    fn frame(world: &World) -> Frame {
        Frame::capture(world, Barrier::Initial, world.observer_stored_rng())
    }

    #[test]
    fn observable_authority_row_beyond_real_v1_budget_is_not_lost() {
        use crate::protocol::snapshot::WorldSnapshot;
        let mut world = World::seeded(90, true);
        let center = world.bosses.boss_pos[0];
        let omitted = 2901;
        for ident in 1..=601 {
            let id = if ident == 601 { omitted } else { ident };
            let pos = if id == omitted { Vec2::splat(200.0) } else { center };
            world.mobs.push(MobEntity::new_test(id, pos, 1));
        }
        world.rebuild_spatial_grid();
        let v1 = |w: &World| {
            let snapshot = WorldSnapshot::from_frame(&w.replication_frame(), 1);
            assert_eq!(snapshot.mobs.len(), 600);
            assert!(snapshot.mobs.iter().all(|mob| mob.id != omitted as u64));
            postcard::to_allocvec(&snapshot).unwrap()
        };
        let before_wire = v1(&world);
        let before = frame(&world);
        world.mobs.row_mut(600).health.current -= 1.0;
        assert_eq!(v1(&world), before_wire);
        let after = frame(&world);
        let diff = first_difference(0, Some(&before), Some(&after)).expect("uncapped logical state");
        assert_eq!(diff.before.unwrap().path, "mobs[600].health.current");
    }

    #[test]
    fn pending_skill_heal_range_is_alive_between_skills_and_combat() {
        use crate::ecs::world::QueuedDamageDrain;
        let mut world = World::seeded(90, true);
        world.damage_queue.push(DamagePacket::boss(None, 10.0, DamageType::Holy, 0.0));
        world.scratch.damage_drains.push(QueuedDamageDrain {
            packets: 0..1, owner: 1, ratio: 0.15, cap: 10.0, healing: 0.0,
        });
        let before = Frame::capture(&world, Barrier::SkillsDone, world.observer_stored_rng());
        world.scratch.damage_drains[0].ratio = 0.25;
        let after = Frame::capture(&world, Barrier::SkillsDone, world.observer_stored_rng());
        let mismatch = first_difference(0, Some(&before), Some(&after)).unwrap();
        assert_eq!(mismatch.before.unwrap().path, "damage_drains[0].ratio");
    }

    #[test]
    fn equal_position_objects_keep_dense_order_not_sorted_identity() {
        use crate::ecs::world::SoulGemEntity;
        let mut world = World::seeded(90, true);
        for id in [20, 10] {
            world.gems.push(SoulGemEntity { id, pos: Vec2::splat(1000.0), xp_value: 2.0, is_magnet: false });
        }
        let old = frame(&world);
        world.gems.clear();
        for id in [10, 20] {
            world.gems.push(SoulGemEntity { id, pos: Vec2::splat(1000.0), xp_value: 2.0, is_magnet: false });
        }
        let changed = frame(&world);
        let mismatch = first_difference(0, Some(&old), Some(&changed)).unwrap();
        assert_eq!(mismatch.before.unwrap().path, "gems[0].id");
    }

    #[test]
    fn rebuilding_spatial_grid_changes_only_the_derived_witness() {
        let mut world = World::seeded(54, true);
        world.mobs.push(MobEntity::new_test(7, Vec2::splat(1000.0), 1));
        world.rebuild_spatial_grid();
        world.mobs.positions_mut()[0] = Vec2::splat(7000.0);
        let stale = frame(&world);
        world.rebuild_spatial_grid();
        let updated = frame(&world);
        assert_eq!(stale.digest, updated.digest);
        assert_ne!(stale.derived_digest, updated.derived_digest);
        let diff = first_difference(0, Some(&stale), Some(&updated)).unwrap();
        assert_eq!(diff.kind, "derived_field");
        assert!(diff.before.unwrap().path.starts_with("derived.grid."));
    }

    #[test]
    fn replicated_visual_order_is_independent_of_logic_and_derived_witnesses() {
        let mut world = World::seeded(54, true);
        let a = (Vec2::ZERO, Vec2::X, 0.1);
        let b = (Vec2::Y, Vec2::X, 0.1);
        world.replace_replicated_arcs([a, b]);
        let first = frame(&world);
        world.replace_replicated_arcs([b, a]);
        let second = frame(&world);
        assert_eq!(first.digest, second.digest);
        assert_eq!(first.derived_digest, second.derived_digest);
        assert_ne!(first.visual_digest, second.visual_digest);
        let diff = first_difference(0, Some(&first), Some(&second)).unwrap();
        assert_eq!(diff.kind, "visual_field");
        assert_eq!(diff.before.unwrap().path, "visual.replicated_arcs[0].from.y");
    }

    #[test]
    fn resource_leaf_and_boss_policy_interval_are_explicit_typed_fields() {
        let mut a = World::seeded(54, true);
        assert!(!a.directors.is_empty());
        let old = frame(&a);
        a.directors.squad_cooldowns[0][15] = -0.0;
        let new = frame(&a);
        let diff = first_difference(0, Some(&old), Some(&new)).unwrap();
        assert_eq!(diff.before.unwrap().path, "directors[0].squad_cooldowns[15]");
        use crate::core::time::{BossDecisionInterval, MatchRules};
        let secs = a.match_rules.cap_seconds();
        a.match_rules = MatchRules::training(secs, BossDecisionInterval::from_millis(50.0));
        let x = frame(&a);
        a.match_rules = MatchRules::training(secs, BossDecisionInterval::from_millis(150.0));
        let y = frame(&a);
        let diff = first_difference(0, Some(&x), Some(&y)).unwrap();
        assert_eq!(diff.before.unwrap().path, "rules.boss_decision_ticks");
    }

    #[test]
    fn presentation_trace_records_real_match_emission_without_changing_gameplay() {
        struct Enabled;
        impl PresentationSink for Enabled {
            fn enabled(&self) -> bool { true }
            fn emit(&mut self, _: PresentationEvent<'_>) {}
        }
        fn case() -> World {
            let mut world = World::seeded(90, true);
            let mut mob = MobEntity::new_test(333, Vec2::splat(1000.0), 1);
            mob.health = Health::new(5.0);
            mob.speed = 0.0;
            world.mobs.push(mob);
            world.rebuild_spatial_grid();
            world.damage_queue.push(DamagePacket::mob(None, 0, 333, 9.0, DamageType::True, 0.0).with_owner(Some(1)));
            world
        }
        let mut enabled = case();
        let mut disabled = case();
        let mut with_trace = case();
        assert!(step_match_with_presentation(&mut Enabled, &mut enabled, None, |_, _| {}).is_some());
        assert!(step_match_with_presentation(&mut NoPresentation, &mut disabled, None, |_, _| {}).is_some());
        let mut fields = Fields::default();
        let mut ordinal = 0;
        {
            let mut pass = trace_sink::TraceSink { inner: &mut Enabled, trace: &mut fields, ordinal: &mut ordinal };
            assert!(step_match_with_presentation(&mut pass, &mut with_trace, None, |_, _| {}).is_some());
        }
        assert_eq!(frame(&enabled), frame(&with_trace));
        assert_eq!(frame(&disabled).digest, frame(&with_trace).digest);
        assert!(!with_trace.mobs.visible().ids().contains(&333));
        assert!(ordinal > 0);
        let tagged: Vec<_> = fields.0.iter().filter(|f| f.path.ends_with(".kind")).collect();
        assert!(fields.0.iter().any(|f| matches!(&f.value, Atom::Text(value) if value.contains("defeated") || value.contains("Defeated"))));
        println!("ordinary presentation order events={ordinal}: {}", serde_json::to_string(&tagged).unwrap());
    }
}
