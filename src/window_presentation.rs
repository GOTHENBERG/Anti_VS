//! Window-owned state and recipes for local effects.
use macroquad::prelude::{Color, GOLD, Vec2, YELLOW};

use crate::core::visual_rand;
use crate::ecs::world::{LightningArc, MatchView, MoveClickEffect, World};
use anti_vs_sim::presentation::{
    AudioEvent, Cue, DamageNotice, PresentationEvent, PresentationSink, Tint,
};

#[derive(Clone, Debug)]
pub struct FloatingTextEntity {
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
    pub lightning_arcs: &'a [LightningArc],
    pub move_click_effects: &'a [MoveClickEffect],
    pub screen_shake: f32,
}

pub struct BossModelInfo {
    pub total_synapses: usize,
    pub generation: u32,
    pub fitness: f32,
}

pub struct RenderFrame<'a> {
    pub state: MatchView<'a>,
    pub effects: VisualEffects<'a>,
    pub boss_model: Option<BossModelInfo>,
}

#[derive(Default)]
pub(crate) struct PresentationState {
    suppressed: bool,
    floating_texts: Vec<FloatingTextEntity>,
    particles: Vec<ParticleEntity>,
    lightning_arcs: Vec<LightningArc>,
    pub(crate) move_click_effects: Vec<MoveClickEffect>,
    screen_shake: f32,
    audio_events: Vec<AudioEvent>,
}

impl PresentationState {
    pub fn add_floating_text(&mut self, pos: Vec2, text: String, color: Color, scale: f32) {
        if self.floating_texts.len() < 300 {
            self.floating_texts.push(FloatingTextEntity {
                pos: pos
                    + Vec2::new(
                        visual_rand::gen_range(-10.0, 10.0),
                        visual_rand::gen_range(-10.0, 5.0),
                    ),
                vel: Vec2::new(visual_rand::gen_range(-15.0, 15.0), -45.0),
                text,
                color,
                lifetime: 0.8,
                scale,
            });
        }
    }

    pub(crate) fn replace_replicated_arcs(&mut self, arcs: impl IntoIterator<Item = LightningArc>) {
        self.lightning_arcs.clear();
        self.lightning_arcs.extend(arcs);
    }

    pub(crate) fn authority_frame<'a>(&'a self, world: &'a World) -> RenderFrame<'a> {
        RenderFrame {
            state: world.match_view(),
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
        self.suppressed = suppressed;
    }

    pub(crate) fn clear_transient_visuals(&mut self) {
        self.particles.clear();
        self.floating_texts.clear();
    }

    fn age_local_effects(&mut self, dt: f32) {
        let effects = self;
        effects.floating_texts.retain_mut(|text| {
            text.pos += text.vel * dt;
            text.lifetime -= dt;
            text.lifetime > 0.0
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

    fn emit(&mut self, event: PresentationEvent<'_>) {
        match event {
            PresentationEvent::Damage { pos, amount, kind } => {
                let (text, tint, scale) = match kind {
                    DamageNotice::BossProjectile => {
                        (format!("-{amount:.0}"), macroquad::prelude::RED, 1.1)
                    }
                    DamageNotice::BossExplosion => {
                        (format!("-{amount:.0}"), macroquad::prelude::RED, 1.4)
                    }
                    DamageNotice::StructureQueued => (format!("-{amount:.0}"), GOLD, 1.0),
                    DamageNotice::StructureProjectile => (format!("-{amount:.0}"), GOLD, 1.1),
                    DamageNotice::Critical => (format!("КРИТ {amount:.0}!"), GOLD, 1.25),
                };
                self.add_floating_text(pos, text, tint, scale);
            }
            PresentationEvent::Text {
                pos,
                text,
                tint,
                scale,
            } => {
                self.add_floating_text(pos, text.to_string(), color(tint), scale);
            }
            PresentationEvent::Burst {
                pos,
                count,
                tint,
                speed,
            } => {
                self.spawn_particles(pos, count, color(tint), speed);
            }
            PresentationEvent::Audio(event) => {
                if self.audio_events.len() < 32 {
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
