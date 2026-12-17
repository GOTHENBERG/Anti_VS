//! Ordered emitted events from a real fixed-tick scenario, kept outside gameplay digests.
use super::{trace_sink::TraceSink, Barrier, Fields, Frame, domain_digest};
use crate::ecs::components::combat::{DamagePacket, DamageType, Health};
use crate::ecs::systems::tick::step_match_with_presentation;
use crate::ecs::world::{MobEntity, World};
use crate::presentation::{NoPresentation, PresentationEvent, PresentationSink};
use glam::Vec2;
use serde::Serialize;
use std::{fs::OpenOptions, io, path::Path};

struct Enabled;
impl PresentationSink for Enabled {
    fn enabled(&self) -> bool { true }
    fn emit(&mut self, _: PresentationEvent<'_>) {}
}
fn fixture() -> World {
    let mut world = World::seeded(90, true);
    let mut mob = MobEntity::new_test(333, Vec2::splat(1000.0), 1);
    mob.health = Health::new(5.0);
    mob.speed = 0.0;
    world.mobs.push(mob);
    world.rebuild_spatial_grid();
    world.damage_queue.push(DamagePacket::mob(None, 0, 333, 9.0, DamageType::True, 0.0).with_owner(Some(1)));
    world
}
#[derive(Serialize)]
struct Receipt {
    schema: &'static str,
    source: &'static str,
    tick: u32,
    event_count: u64,
    authoritative_digest: String,
    ordered_presentation_digest: String,
    emitted: Vec<super::Field>,
}
pub(crate) fn write_effect_probe(path: &Path) -> io::Result<()> {
    let mut ordinary = fixture();
    let mut wrapped = fixture();
    let mut disabled = fixture();
    let mut fields = Fields::default();
    let mut n = 0;
    {
        let mut sink = TraceSink { inner: &mut Enabled, trace: &mut fields, ordinal: &mut n };
        if step_match_with_presentation(&mut sink, &mut wrapped, None, |_, _| {}).is_none()
            || step_match_with_presentation(&mut Enabled, &mut ordinary, None, |_, _| {}).is_none()
            || step_match_with_presentation(&mut NoPresentation, &mut disabled, None, |_, _| {}).is_none()
        { return Err(io::Error::other("presentation probe did not step")); }
    }
    let tick = wrapped.simulation_tick;
    let phase = Barrier::TickCommitted;
    let trace = Frame::capture(&wrapped, phase, wrapped.observer_stored_rng());
    let plain = Frame::capture(&ordinary, phase, ordinary.observer_stored_rng());
    let no = Frame::capture(&disabled, phase, disabled.observer_stored_rng());
    if trace != plain || trace.digest != no.digest || n == 0 || wrapped.mobs.visible().ids().contains(&333) {
        return Err(io::Error::other("presentation tracing perturbed authoritative state"));
    }
    let out = Receipt {
        schema: "anti-vs-s00.3/presentation-events-p2",
        source: "ordinary tick with a queued hit, no external graphics or audio receiver",
        tick, event_count: n, authoritative_digest: trace.digest,
        ordered_presentation_digest: domain_digest("emitted-presentation", tick, phase, &fields.0),
        emitted: fields.0,
    };
    let f = OpenOptions::new().write(true).create_new(true).open(path)?;
    serde_json::to_writer_pretty(f, &out).map_err(io::Error::other)
}
