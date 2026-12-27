//! Window-owned state and recipes for local effects.
use macroquad::prelude::{Color, GOLD, Vec2, YELLOW};

use crate::core::visual_rand;
use crate::render::mob_hits::HitStore;
use crate::ecs::world::{LightningArc, MatchView, MoveClickEffect, World};
use anti_vs_sim::presentation::{
    AudioEvent, Cue, DamageNotice, PresentationEvent, PresentationSink, Tint,
};

/// Explicit window-local classification; never infer gameplay events from strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FloatKind {
    Label,
    Damage,
    BossDamage,
    Critical,
    Recovery,
}

#[derive(Clone, Debug)]
pub struct FloatingTextEntity {
    pub(crate) kind: FloatKind,
    pub(crate) lane: u8,
    pub pos: Vec2,
    pub vel: Vec2,
    pub text: String,
    pub color: Color,
    pub lifetime: f32,
    pub scale: f32,
}

#[derive(Clone, Debug)]
pub struct ParticleEntity {
    pub pos: Vec2,
    pub vel: Vec2,
    pub color: Color,
    pub radius: f32,
    pub lifetime: f32,
    pub max_lifetime: f32,
}

pub struct VisualEffects<'a> {
    pub floating_texts: &'a [FloatingTextEntity],
    pub particles: &'a [ParticleEntity],
    pub(crate) lodge_lights: &'a [(Vec2, f32)],
    pub lightning_arcs: &'a [LightningArc],
    pub move_click_effects: &'a [MoveClickEffect],
    pub screen_shake: f32,
}

// The existing AltarSpawn burst is the only trigger. No new network
// traffic or timer heuristics; clients without the event keep a steady door.
const LODGE_FADE: f32 = 0.18;
impl VisualEffects<'_> {
    pub(crate) fn lodge_opening(&self, pos: Vec2) -> f32 {
        self.lodge_lights.iter().rev().find(|(p, _)| *p == pos)
            .map_or(0., |(_, remaining)| (remaining / LODGE_FADE).clamp(0., 1.))
    }
}

pub struct BossModelInfo {
    pub total_synapses: usize,
    pub generation: u32,
    pub fitness: f32,
}

/// Optional display position of slot zero in this frame's rotated guest roster.
#[derive(Clone, Copy, Default)]
pub(crate) struct LocalDrawPose(pub(crate) Option<Vec2>);

impl LocalDrawPose {
    pub(crate) fn at(self, slot: usize, sampled: Vec2) -> Vec2 {
        if slot == 0 { self.0.unwrap_or(sampled) } else { sampled }
    }

    pub(crate) fn camera_target(self, follow: bool, target: Vec2) -> Vec2 {
        if follow { self.at(0, target) } else { target }
    }
}

pub struct RenderFrame<'a> {
    pub(crate) local_draw: LocalDrawPose,
    pub state: MatchView<'a>,
    pub effects: VisualEffects<'a>,
    pub boss_model: Option<BossModelInfo>,
    pub(crate) mob_hits: Option<&'a HitStore>,
}

impl RenderFrame<'_> {
    pub(crate) fn with_local_draw(mut self, draw: LocalDrawPose) -> Self {
        self.local_draw = draw;
        self
    }

    pub(crate) fn boss_draw_pos(&self, slot: usize) -> Vec2 {
        self.local_draw.at(slot, self.state.bosses.boss_pos[slot])
    }
}

#[derive(Default)]
pub(crate) struct PresentationState {
    suppressed: bool,
    mob_hits: HitStore,
    hud_epoch: u32,
    next_lane: u8,
    floating_texts: Vec<FloatingTextEntity>,
    particles: Vec<ParticleEntity>,
    lodge_lights: Vec<(Vec2, f32)>,
    lightning_arcs: Vec<LightningArc>,
    pub(crate) move_click_effects: Vec<MoveClickEffect>,
    screen_shake: f32,
    audio_events: Vec<AudioEvent>,
}

impl PresentationState {
    pub fn add_floating_text(&mut self, pos: Vec2, text: String, color: Color, scale: f32) {
        self.push_text(pos, text, color, scale, FloatKind::Label);
    }

    fn push_text(&mut self, pos: Vec2, text: String, color: Color, scale: f32, kind: FloatKind) {
        if self.floating_texts.len() >= 300 {
            return;
        }
        // Keep the existing random stream for ordinary labels and other VFX.
        // Combat labels instead follow bounded, deterministic screen-space arcs.
        let jitter = Vec2::new(visual_rand::gen_range(-10., 10.), visual_rand::gen_range(-10., 5.));
        let velocity = Vec2::new(visual_rand::gen_range(-15., 15.), -45.);
        let lane = self.next_lane;
        let plain = kind == FloatKind::Label;
        if !plain {
            self.next_lane = lane.wrapping_add(1);
        }
        self.floating_texts.push(FloatingTextEntity {
            pos: if plain { pos + jitter } else { pos },
            vel: if plain { velocity } else { Vec2::ZERO },
            text, color, lifetime: 0.8, scale, kind, lane,
        });
    }

    pub(crate) fn hud_epoch(&self) -> u32 {
        self.hud_epoch
    }

    pub(crate) fn replace_replicated_arcs(&mut self, arcs: impl IntoIterator<Item = LightningArc>) {
        self.lightning_arcs.clear();
        self.lightning_arcs.extend(arcs);
    }

    pub(crate) fn authority_frame<'a>(&'a self, world: &'a World) -> RenderFrame<'a> {
        RenderFrame {
            state: world.match_view(),
            local_draw: LocalDrawPose::default(),
            mob_hits: self.mob_hits(),
            effects: VisualEffects {
                lightning_arcs: world.lightning_arcs(),
                ..self.visual_effects()
            },
            boss_model: world.boss_model.as_ref().map(|model| BossModelInfo {
                total_synapses: model.total_synapses,
                generation: model.generation,
                fitness: model.fitness,
            }),
        }
    }

    pub fn visual_effects(&self) -> VisualEffects<'_> {
        VisualEffects {
            floating_texts: &self.floating_texts,
            particles: &self.particles,
            lodge_lights: &self.lodge_lights,
            lightning_arcs: &self.lightning_arcs,
            move_click_effects: &self.move_click_effects,
            screen_shake: self.screen_shake,
        }
    }

    pub(crate) fn interactive() -> Self {
        Self {
            floating_texts: Vec::with_capacity(500),
            particles: Vec::with_capacity(2000),
            ..Self::default()
        }
    }

    fn emit_particle(&mut self, event: ParticleEntity) {
        self.particles.push(event);
    }
}

impl PresentationState {
    pub(crate) fn set_suppressed(&mut self, suppressed: bool) {
        if suppressed {
            self.reset_mob_hits();
        }
        self.suppressed = suppressed;
    }

    pub(crate) fn mob_hits(&self) -> Option<&HitStore> {
        (!self.suppressed).then_some(&self.mob_hits)
    }

    pub(crate) fn reset_mob_hits(&mut self) {
        self.mob_hits.get_mut().reset();
        self.lodge_lights.clear();
        // The existing guest discontinuity hook also covers missed snapshots
        // with an unchanged player ID. No additional data goes on the wire.
        self.hud_epoch = self.hud_epoch.wrapping_add(1);
    }

    pub(crate) fn clear_transient_visuals(&mut self) {
        self.particles.clear();
        self.lodge_lights.clear();
        self.floating_texts.clear();
    }

    fn age_local_effects(&mut self, dt: f32) {
        let effects = self;
        effects.floating_texts.retain_mut(|text| {
            text.pos += text.vel * dt;
            text.lifetime -= dt;
            text.lifetime > 0.0
        });
        effects.lodge_lights.retain_mut(|(_, remaining)| {
            *remaining -= dt;
            *remaining > 0.
        });
        effects.particles.retain_mut(|particle| {
            particle.pos += particle.vel * dt;
            particle.vel *= 0.95;
            particle.lifetime -= dt;
            particle.lifetime > 0.0
        });
        if effects.screen_shake > 0.0 {
            effects.screen_shake = (effects.screen_shake - dt * 15.0).max(0.0);
        }
        effects.move_click_effects.retain_mut(|effect| {
            effect.timer -= dt;
            effect.timer > 0.0
        });
    }

    pub(crate) fn pending_audio_events(&self) -> &[AudioEvent] {
        &self.audio_events
    }

    pub(crate) fn drain_audio_events(&mut self) -> impl Iterator<Item = AudioEvent> + '_ {
        self.audio_events.drain(..)
    }

    fn spawn_particles(&mut self, pos: Vec2, count: usize, color: Color, speed_range: f32) {
        if self.particles.len() + count < 1500 {
            for _ in 0..count {
                let angle = visual_rand::gen_range(0.0, std::f32::consts::PI * 2.0);
                let speed = visual_rand::gen_range(20.0, speed_range);
                let vel = Vec2::new(angle.cos(), angle.sin()) * speed;
                let lifetime = visual_rand::gen_range(0.2, 0.5);
                self.particles.push(ParticleEntity {
                    pos,
                    vel,
                    color,
                    radius: visual_rand::gen_range(1.5, 3.5),
                    lifetime,
                    max_lifetime: lifetime,
                });
            }
        }
    }
}

fn color(tint: Tint) -> Color {
    match tint {
        Tint::LightGray => Color::new(0.78, 0.78, 0.78, 1.00),
        Tint::DarkGray => Color::new(0.31, 0.31, 0.31, 1.00),
        Tint::Yellow => Color::new(0.99, 0.98, 0.00, 1.00),
        Tint::Gold => Color::new(1.00, 0.80, 0.00, 1.00),
        Tint::Orange => Color::new(1.00, 0.63, 0.00, 1.00),
        Tint::Red => Color::new(0.90, 0.16, 0.22, 1.00),
        Tint::Maroon => Color::new(0.75, 0.13, 0.22, 1.00),
        Tint::Green => Color::new(0.00, 0.89, 0.19, 1.00),
        Tint::Lime => Color::new(0.00, 0.62, 0.18, 1.00),
        Tint::SkyBlue => Color::new(0.40, 0.75, 1.00, 1.00),
        Tint::Blue => Color::new(0.00, 0.47, 0.95, 1.00),
        Tint::Purple => Color::new(0.78, 0.48, 1.00, 1.00),
        Tint::Violet => Color::new(0.53, 0.24, 0.75, 1.00),
        Tint::DarkPurple => Color::new(0.44, 0.12, 0.49, 1.00),
        Tint::White => Color::new(1.00, 1.00, 1.00, 1.00),
        Tint::Blank => Color::new(0.00, 0.00, 0.00, 0.00),
        Tint::Magenta => Color::new(1.00, 0.00, 1.00, 1.00),
        Tint::AltarBuilt => Color::new(0.6, 0.0, 0.8, 1.0),
        Tint::AegisParry => Color::new(0.3, 0.9, 1.0, 1.0),
        Tint::MushroomHeal => Color::new(0.1, 0.95, 0.55, 1.0),
        Tint::CathedralAura => Color::new(1.0, 0.9, 0.3, 0.9),
        Tint::BansheeWail => Color::new(0.4, 1.0, 0.7, 0.9),
        Tint::AegisOrbiters => Color::new(0.3, 0.9, 1.0, 0.9),
        Tint::InvincibleBastion => Color::new(0.35, 0.95, 1.0, 0.95),
        Tint::AltarSpawn => Color::new(0.6, 0.1, 0.8, 0.7),
    }
}

impl PresentationSink for PresentationState {
    fn enabled(&self) -> bool {
        !self.suppressed
    }

    fn mob_defeated(&mut self, pos: Vec2, radius: f32, id: usize) {
        if !self.suppressed {
            self.mob_hits.get_mut().defeated(pos, radius, id);
        }
    }

    fn emit(&mut self, event: PresentationEvent<'_>) {
        match event {
            PresentationEvent::Damage { pos, amount, kind } => {
                if !amount.is_finite() || amount <= 0. || self.floating_texts.len() >= 300 {
                    return;
                }
                let size = 0.95 + (amount / 150.).min(1.).sqrt() * 0.48;
                let (style, tint, scale) = match kind {
                    DamageNotice::Critical => (FloatKind::Critical, Color::from_hex(0xffa53a), size + 0.25),
                    DamageNotice::BossProjectile | DamageNotice::BossExplosion =>
                        (FloatKind::BossDamage, Color::from_hex(0xffefcd), size),
                    DamageNotice::StructureQueued | DamageNotice::StructureProjectile =>
                        (FloatKind::Damage, Color::from_hex(0xffefcd), size),
                };
                // These are the game's damage notices, not a claim about net HP lost.
                let text = match (style, amount < 0.5) {
                    (FloatKind::Critical, true) => "КРИТ <1!".to_owned(),
                    (FloatKind::Critical, false) => format!("КРИТ {amount:.0}!"),
                    (_, true) => "-<1".to_owned(),
                    (_, false) => format!("-{amount:.0}"),
                };
                self.push_text(pos, text, tint, scale, style);
            }
            PresentationEvent::Text { pos, text, tint, scale } => {
                if matches!(tint, Tint::MushroomHeal) {
                    // The game's own aura label describes a rate, not a heal amount.
                    self.push_text(pos, text.to_string(), Color::from_hex(0x73edac), scale, FloatKind::Recovery);
                } else {
                    self.add_floating_text(pos, text.to_string(), color(tint), scale);
                }
            }
            PresentationEvent::Burst {
                pos,
                count,
                tint,
                speed,
            } => {
                if matches!(tint, Tint::AltarSpawn) && !self.suppressed && self.lodge_lights.len() < 128 {
                    self.lodge_lights.push((pos, LODGE_FADE));
                }
                self.spawn_particles(pos, count, color(tint), speed);
            }
            PresentationEvent::Audio(event) => {
                // Bounded by the finite vocabulary, not the population. Never
                // evict a late warning because a swarm fired first this tick.
                if !self.audio_events.contains(&event) {
                    self.audio_events.push(event);
                }
            }
            PresentationEvent::Shake(amount) => self.screen_shake = amount,
            PresentationEvent::Age(dt) => self.age_local_effects(dt),
            PresentationEvent::Cue(cue) => self.play_cue(cue),
        }
    }
}

impl PresentationState {
    fn play_cue(&mut self, cue: Cue) {
        match cue {
            Cue::Dash { from, to } => {
                self.emit(PresentationEvent::Audio(AudioEvent::BossDash));
                self.spawn_particles(from, 20, GOLD, 120.0);
                self.spawn_particles(to, 20, YELLOW, 140.0);
                self.add_floating_text(to, "РЫВОК (DASH)!".to_string(), YELLOW, 1.3);
            }
            Cue::MeditationSpark { pos } => {
                if visual_rand::gen_range(0.0, 1.0) < 0.40 {
                    self.emit_particle(ParticleEntity {
                        pos: pos
                            + Vec2::new(
                                visual_rand::gen_range(-25.0, 25.0),
                                visual_rand::gen_range(-25.0, 25.0),
                            ),
                        vel: Vec2::new(visual_rand::gen_range(-10.0, 10.0), -40.0),
                        color: Color::new(0.2, 1.0, 0.4, 0.85),
                        radius: 3.0,
                        lifetime: 0.7,
                        max_lifetime: 0.7,
                    });
                }
            }
            Cue::MushroomSpores { pos, radius } => {
                if visual_rand::gen_range(0.0, 1.0) < 0.65 {
                    let ang = visual_rand::gen_range(0.0, std::f32::consts::PI * 2.0);
                    let dist = visual_rand::gen_range(0.0, radius);
                    let spore_x = ang.cos() * dist;
                    let spore_y = ang.sin() * dist;
                    let spore_col = if visual_rand::gen_range(0.0, 1.0) < 0.5 {
                        Color::new(0.15, 1.0, 0.60, 0.90) // изумрудные споры
                    } else {
                        Color::new(0.20, 0.90, 1.00, 0.90) // бирюзовые споры
                    };
                    self.emit_particle(ParticleEntity {
                        pos: pos + Vec2::new(spore_x, spore_y),
                        vel: Vec2::new(
                            visual_rand::gen_range(-6.0, 6.0),
                            visual_rand::gen_range(-32.0, -14.0),
                        ),
                        color: spore_col,
                        radius: visual_rand::gen_range(2.0, 4.2),
                        lifetime: 0.80,
                        max_lifetime: 0.80,
                    });
                }
            }
            Cue::Miasma { pos } => {
                if visual_rand::gen_range(0.0, 1.0) < 0.25 {
                    self.emit_particle(ParticleEntity {
                        pos: pos
                            + Vec2::new(
                                visual_rand::gen_range(-14.0, 14.0),
                                visual_rand::gen_range(-14.0, 14.0),
                            ),
                        vel: Vec2::new(
                            visual_rand::gen_range(-10.0, 10.0),
                            visual_rand::gen_range(-25.0, -8.0),
                        ),
                        color: Color::new(0.65, 0.15, 0.85, 0.75),
                        radius: 2.2,
                        lifetime: 0.35,
                        max_lifetime: 0.35,
                    });
                }
            }
            Cue::SoulLinkSpark { pos, toward } => {
                if visual_rand::gen_range(0.0, 1.0) < 0.25 {
                    self.emit_particle(ParticleEntity {
                        pos,
                        vel: (toward - pos).normalize_or_zero() * 45.0,
                        color: Color::new(0.4, 0.9, 1.0, 0.9),
                        radius: 3.5,
                        lifetime: 0.35,
                        max_lifetime: 0.35,
                    });
                }
            }
            Cue::HitSpark { pos, tint } => {
                self.emit_particle(ParticleEntity {
                    pos,
                    vel: Vec2::new(
                        visual_rand::gen_range(-30.0, 30.0),
                        visual_rand::gen_range(-30.0, 30.0),
                    ),
                    color: color(tint),
                    radius: 3.0,
                    lifetime: 0.25,
                    max_lifetime: 0.25,
                });
            }
        }
    }
}

#[cfg(test)]
mod hud_notice_tests {
    use super::*;

    #[test]
    fn only_the_spawn_burst_lights_its_own_door_and_fades_on_the_effect_clock() {
        let mut p = PresentationState::interactive();
        let burst = |tint| PresentationEvent::Burst { pos: Vec2::X, count: 5, tint, speed: 40. };
        for other in [Tint::Purple, Tint::AltarBuilt] {
            p.emit(burst(other));
        }
        assert_eq!(p.visual_effects().lodge_opening(Vec2::X), 0.);
        p.emit(burst(Tint::AltarSpawn));
        assert_eq!(p.particles.len(), 15);
        assert_eq!(p.visual_effects().lodge_opening(Vec2::X), 1.);
        assert_eq!(p.visual_effects().lodge_opening(Vec2::Y), 0.);
        p.emit(PresentationEvent::Age(0.09));
        assert_eq!(p.visual_effects().lodge_opening(Vec2::X), 0.5);
        p.emit(PresentationEvent::Age(0.091));
        assert!(p.lodge_lights.is_empty());
        p.emit(burst(Tint::AltarSpawn));
        p.clear_transient_visuals();
        assert!(p.lodge_lights.is_empty());
        p.set_suppressed(true);
        p.emit(burst(Tint::AltarSpawn));
        assert!(p.lodge_lights.is_empty());
    }

    #[test]
    fn only_explicit_critical_emits_critical_never_parse_color_or_words() {
        let mut p = PresentationState::interactive();
        for kind in [DamageNotice::BossProjectile, DamageNotice::Critical,
                     DamageNotice::StructureProjectile, DamageNotice::BossExplosion,
                     DamageNotice::StructureQueued] {
            p.emit(PresentationEvent::Damage { pos: Vec2::X, amount: 42., kind });
        }
        p.emit(PresentationEvent::Text { pos: Vec2::X, text: format_args!("КРИТ 42!"), tint: Tint::Green, scale: 1. });
        p.emit(PresentationEvent::Text { pos: Vec2::X, text: format_args!("АУРА"), tint: Tint::MushroomHeal, scale: 0.85 });
        let labels = &p.floating_texts;
        assert_eq!(labels.len(),7);
        assert_eq!(labels[0].text, "-42");
        assert_eq!(labels[1].text, "КРИТ 42!");
        assert_eq!(labels[0].kind, FloatKind::BossDamage);
        assert_eq!(labels[2].kind, FloatKind::Damage);
        assert_eq!(labels[3].kind, FloatKind::BossDamage);
        assert_eq!(labels[1].kind, FloatKind::Critical);
        assert_ne!(labels[0].lane, labels[1].lane);
        assert_ne!(labels[0].color, labels[1].color);
        assert!(labels[0].scale < labels[1].scale);
        assert_eq!(labels[5].kind, FloatKind::Label);
        assert_eq!(labels[6].kind, FloatKind::Recovery);
        assert_eq!(labels[6].text, "АУРА");
        p.emit(PresentationEvent::Age(0.81));
        assert!(p.floating_texts.is_empty());
    }

    #[test]
    fn invalid_or_zero_notices_skipped_slots_and_size_are_bounded() {
        let mut p = PresentationState::default();
        for amount in [0.,-5.,f32::NAN,f32::INFINITY] {
            p.emit(PresentationEvent::Damage { pos: Vec2::ZERO, amount, kind: DamageNotice::Critical });
        }
        assert!(p.floating_texts.is_empty());
        for i in 0..400 {
            let amount = if i == 0 {0.01} else {f32::MAX};
            p.emit(PresentationEvent::Damage { pos: Vec2::ZERO, amount, kind: DamageNotice::BossExplosion });
        }
        assert_eq!(p.floating_texts.len(),300);
        assert_eq!(p.floating_texts[0].text,"-<1");
        assert!(p.floating_texts[0].scale < p.floating_texts[1].scale);
        assert!(p.floating_texts[1].scale < 1.5);
        let epoch = p.hud_epoch();
        p.reset_mob_hits();
        assert_ne!(p.hud_epoch(),epoch);
    }
}
