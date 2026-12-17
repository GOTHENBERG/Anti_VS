use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use macroquad::prelude::*;
use serde::Serialize;

use super::{MobLayout, gpu_profile, populate_bench_world};
use crate::allocation_profile::{AllocationCounters, measure};
use crate::content::mobs::spawn_single_mob_at_pos;
use crate::core::spatial_grid::DEFAULT_SPATIAL_BACKEND;
use crate::core::time::GameClock;
use crate::core::{MAP_HEIGHT, MAP_WIDTH};
use crate::ecs::world::{MoveClickEffect, World};
use crate::window_presentation::{FloatingTextEntity, ParticleEntity, RenderFrame, VisualEffects};
use crate::render::font::GameFonts;
use crate::render::gl_metrics::{GlMetrics, Recorder};
use crate::render::main_menu::BossControlScheme;
use crate::render::mob_culling::{
    MobCullProfile, MobCullingAudit, MobCullingMetrics, MobCullingMode, audit_mob_culling,
    measure_hero_label_extent,
};
use crate::render::renderer::{render_world, render_world_profiled};
use crate::render::textures::GameTextures;
use crate::render::ui::{BossHudCache, DirectorHudCache, render_boss_ui, render_director_ui};

const VISIBLE_MOBS: [usize; 3] = [1_000, 5_000, 20_000];
const OFFSCREEN_MOBS: usize = 4_096;
const WARMUP_FRAMES: usize = 5;
const MEASURED_FRAMES: usize = 16;
const MAX_DRAIN_FRAMES: usize = 8;
const FIXTURE_SEED: u64 = 0xA009_0001;
const ZOOMS: [(&str, f32); 3] = [("near", 0.95), ("mid", 0.45), ("wide", 0.25)];

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Tiers {
    Single,
    Mixed,
}

impl Tiers {
    fn tier(self, index: usize) -> u8 {
        match self {
            Self::Single => 1,
            Self::Mixed if index < 2 => 17 + index as u8,
            Self::Mixed => (index % 16 + 1) as u8,
        }
    }
}

fn fixed_position(index: usize) -> Vec2 {
    // Irrational rotations distribute a reproducible prefix of points throughout the viewport.
    let x = (0.5 + index as f64 * 0.754_877_666_246_692_7).fract() as f32;
    let y = (0.5 + index as f64 * 0.569_840_290_998_053_2).fract() as f32;
    vec2(x, y) * 2.0 - Vec2::ONE
}

fn fixture(
    viewport: Vec2,
    zoom: f32,
    center: Vec2,
    visible: usize,
    tiers: Tiers,
) -> io::Result<World> {
    crate::core::rand::seed(FIXTURE_SEED);
    let mut world = populate_bench_world(
        DEFAULT_SPATIAL_BACKEND,
        0,
        1,
        MobLayout::Scattered,
        false,
        160,
        240,
    );
    let half = viewport / (2.0 * zoom);
    let visible_extent = half - Vec2::splat(112.0);
    let outside_start = half.x + 320.0;
    let outside_end = center.x - 160.0;
    if visible_extent.min_element() <= 0.0 || outside_start >= outside_end {
        return Err(io::Error::other(
            "viewport too small or too large for fixed render fixture",
        ));
    }
    world.mobs.reserve(visible + OFFSCREEN_MOBS);
    for index in 0..visible {
        let pos = center + fixed_position(index) * visible_extent;
        spawn_single_mob_at_pos(&mut world, tiers.tier(index), pos);
    }
    for index in 0..OFFSCREEN_MOBS {
        let offset = fixed_position(index + 40_000);
        let side = if index % 2 == 0 { 1.0 } else { -1.0 };
        let x = outside_start + (outside_end - outside_start) * (offset.x + 1.0) * 0.5;
        let pos = center + vec2(x * side, offset.y * (center.y - 160.0));
        spawn_single_mob_at_pos(&mut world, tiers.tier(index + 2), pos);
    }
    world.rebuild_spatial_grid();
    Ok(world)
}

#[derive(Default)]
struct Effects {
    particles: Vec<ParticleEntity>,
    floating_texts: Vec<FloatingTextEntity>,
    lightning_arcs: Vec<(Vec2, Vec2, f32)>,
    move_click_effects: Vec<MoveClickEffect>,
}

impl Effects {
    fn populated(center: Vec2, extent: Vec2) -> Self {
        let pos = |index| center + fixed_position(index) * extent;
        Self {
            particles: (0..640)
                .map(|index| ParticleEntity {
                    pos: pos(index + 17),
                    vel: Vec2::ZERO,
                    color: if index % 2 == 0 { SKYBLUE } else { ORANGE },
                    radius: 2.0 + (index % 7) as f32 * 0.4,
                    lifetime: 0.24,
                    max_lifetime: 0.45,
                })
                .collect(),
            floating_texts: (0..64)
                .map(|index| FloatingTextEntity {
                    kind: crate::window_presentation::FloatKind::Label,
                    lane: 0,
                    pos: pos(index + 801),
                    vel: Vec2::ZERO,
                    text: (24 + index * 3).to_string(),
                    color: if index % 2 == 0 { YELLOW } else { LIME },
                    lifetime: 0.55,
                    scale: 1.0,
                })
                .collect(),
            lightning_arcs: (0..24)
                .map(|index| (pos(index + 3_101), pos(index + 3_111), 0.16))
                .collect(),
            move_click_effects: (0..8)
                .map(|index| MoveClickEffect {
                    pos: pos(index + 4_011),
                    timer: 0.2,
                    duration: 0.5,
                })
                .collect(),
        }
    }

    fn view(&self) -> VisualEffects<'_> {
        VisualEffects {
            floating_texts: &self.floating_texts,
            particles: &self.particles,
            lodge_lights: &[],
            lightning_arcs: &self.lightning_arcs,
            move_click_effects: &self.move_click_effects,
            screen_shake: 0.0,
        }
    }

    fn counts(&self) -> EffectCounts {
        EffectCounts {
            particles: self.particles.len(),
            floating_texts: self.floating_texts.len(),
            lightning_arcs: self.lightning_arcs.len(),
            move_click_effects: self.move_click_effects.len(),
        }
    }
}

#[derive(Serialize)]
struct EffectCounts {
    particles: usize,
    floating_texts: usize,
    lightning_arcs: usize,
    move_click_effects: usize,
}

struct Scene<'a> {
    frame: RenderFrame<'a>,
    clock: &'a GameClock,
    center: Vec2,
    viewport: Vec2,
    zoom: f32,
    minimap: Option<bool>,
    submitted: usize,
}

struct WorldDraw {
    geometry: Duration,
    submit: Duration,
    culling: Option<MobCullingMetrics>,
}

#[derive(Serialize)]
struct FrameSample {
    world_geometry_ms: f64,
    hud_geometry_ms: f64,
    world_submit_ms: f64,
    hud_submit_ms: f64,
    present_wait_ms: f64,
    cpu_before_present_ms: f64,
    frame_ms: f64,
    culling_ms: Option<f64>,
    culling_candidates: Option<usize>,
    mobs_submitted: usize,
    used_spatial_grid: bool,
    mouse_position: [f32; 2],
    world_allocations: AllocationRecord,
    hud_allocations: AllocationRecord,
    world_gl: Option<GlMetrics>,
    hud_gl: Option<GlMetrics>,
}

#[derive(Default, Serialize)]
struct AllocationRecord {
    allocations: usize,
    reallocations: usize,
    requested_bytes: usize,
}

impl From<AllocationCounters> for AllocationRecord {
    fn from(counters: AllocationCounters) -> Self {
        Self {
            allocations: counters.allocations,
            reallocations: counters.reallocations,
            requested_bytes: counters.requested_bytes,
        }
    }
}

#[derive(Serialize)]
struct Profile {
    mode: &'static str,
    culling_setup_ms: Option<f64>,
    frames: Vec<FrameSample>,
    world_gpu_ms: Vec<f64>,
    hud_gpu_ms: Vec<f64>,
    summary: Summary,
}

#[derive(Serialize)]
struct Percentiles {
    samples: usize,
    p50: f64,
    p95: f64,
}

impl Percentiles {
    fn measure(samples: impl IntoIterator<Item = f64>) -> Option<Self> {
        let mut values: Vec<_> = samples.into_iter().collect();
        if values.is_empty() {
            return None;
        }
        values.sort_unstable_by(f64::total_cmp);
        let at = |pct| super::percentile_us(&values, pct);
        Some(Self {
            samples: values.len(),
            p50: at(0.5),
            p95: at(0.95),
        })
    }
}

#[derive(Serialize)]
struct Summary {
    frame_ms: Option<Percentiles>,
    cpu_before_present_ms: Option<Percentiles>,
    world_geometry_ms: Option<Percentiles>,
    hud_geometry_ms: Option<Percentiles>,
    world_submit_ms: Option<Percentiles>,
    hud_submit_ms: Option<Percentiles>,
    present_wait_ms: Option<Percentiles>,
    culling_ms: Option<Percentiles>,
    world_gpu_ms: Option<Percentiles>,
    hud_gpu_ms: Option<Percentiles>,
    world_gl: GlSummary,
    hud_gl: GlSummary,
    world_allocations: AllocationSummary,
    hud_allocations: AllocationSummary,
}

#[derive(Serialize)]
struct GlSummary {
    draw_calls: Option<Percentiles>,
    buffer_upload_bytes: Option<Percentiles>,
    texture_upload_bytes: Option<Percentiles>,
    resident_texture_bytes: Option<Percentiles>,
    unsupported_texture_calls: Option<Percentiles>,
}

#[derive(Serialize)]
struct AllocationSummary {
    allocations: Option<Percentiles>,
    reallocations: Option<Percentiles>,
    requested_bytes: Option<Percentiles>,
}

fn summarize(frames: &[FrameSample], world_gpu: &[f64], hud_gpu: &[f64]) -> Summary {
    let timing = |field: fn(&FrameSample) -> f64| Percentiles::measure(frames.iter().map(field));
    let gl = |pass: fn(&FrameSample) -> Option<GlMetrics>| {
        let values = |field: fn(GlMetrics) -> u64| {
            Percentiles::measure(frames.iter().filter_map(pass).map(|s| field(s) as f64))
        };
        GlSummary {
            draw_calls: values(|s| s.draw_calls),
            buffer_upload_bytes: values(|s| s.buffer_upload_bytes),
            texture_upload_bytes: values(|s| s.texture_upload_bytes),
            resident_texture_bytes: values(|s| s.resident_texture_bytes),
            unsupported_texture_calls: values(|s| s.unsupported_texture_calls),
        }
    };
    let alloc = |pass: fn(&FrameSample) -> &AllocationRecord| {
        let values = |field: fn(&AllocationRecord) -> usize| {
            Percentiles::measure(frames.iter().map(pass).map(|s| field(s) as f64))
        };
        AllocationSummary {
            allocations: values(|s| s.allocations),
            reallocations: values(|s| s.reallocations),
            requested_bytes: values(|s| s.requested_bytes),
        }
    };
    Summary {
        frame_ms: timing(|s| s.frame_ms),
        cpu_before_present_ms: timing(|s| s.cpu_before_present_ms),
        world_geometry_ms: timing(|s| s.world_geometry_ms),
        hud_geometry_ms: timing(|s| s.hud_geometry_ms),
        world_submit_ms: timing(|s| s.world_submit_ms),
        hud_submit_ms: timing(|s| s.hud_submit_ms),
        present_wait_ms: timing(|s| s.present_wait_ms),
        culling_ms: Percentiles::measure(frames.iter().filter_map(|s| s.culling_ms)),
        world_gpu_ms: Percentiles::measure(world_gpu.iter().copied()),
        hud_gpu_ms: Percentiles::measure(hud_gpu.iter().copied()),
        world_gl: gl(|s| s.world_gl),
        hud_gl: gl(|s| s.hud_gl),
        world_allocations: alloc(|s| &s.world_allocations),
        hud_allocations: alloc(|s| &s.hud_allocations),
    }
}

fn millis(value: Duration) -> f64 {
    value.as_secs_f64() * 1000.0
}

struct Graphics<'a> {
    director_hud: DirectorHudCache,
    boss_hud: BossHudCache,
    fonts: &'a GameFonts,
    textures: &'a GameTextures,
    recorder: Option<&'a Recorder>,
}

impl Graphics<'_> {
    fn gl_snapshot(&self, enabled: bool) -> Option<GlMetrics> {
        enabled
            .then(|| self.recorder.map(Recorder::snapshot))
            .flatten()
    }

    fn draw_world(
        &self,
        scene: &Scene<'_>,
        culling: Option<&mut MobCullProfile<'_>>,
        timer: Option<&mut gpu_profile::Timer>,
    ) -> WorldDraw {
        let geometry_started = Instant::now();
        set_camera(&Camera2D {
            target: scene.center,
            zoom: Vec2::splat(2.0 * scene.zoom) / scene.viewport,
            ..Default::default()
        });
        clear_background(BLACK);
        let culling = match culling {
            Some(selector) => Some(render_world_profiled(
                &scene.frame,
                self.fonts,
                self.textures,
                scene.center,
                scene.zoom,
                selector,
            )),
            None => {
                render_world(
                    &scene.frame,
                    self.fonts,
                    self.textures,
                    scene.center,
                    scene.zoom,
                );
                None
            }
        };
        let geometry = geometry_started.elapsed();
        let submit_started = Instant::now();
        timed_flush(timer, set_default_camera);
        WorldDraw {
            geometry,
            submit: submit_started.elapsed(),
            culling,
        }
    }

    fn draw_hud(
        &mut self,
        scene: &Scene<'_>,
        timer: Option<&mut gpu_profile::Timer>,
    ) -> (Duration, Duration) {
        let geometry_started = Instant::now();
        if let Some(minimap) = scene.minimap {
            render_director_ui(
                &scene.frame,
                scene.clock,
                self.fonts,
                scene.center,
                scene.zoom,
                self.textures,
                true,
                "Profile Track",
                minimap,
                &mut self.director_hud,
            );
        } else {
            render_boss_ui(
                &scene.frame.state,
                scene.clock,
                self.fonts,
                self.textures,
                true,
                "Profile Track",
                BossControlScheme::DirectKeyboard,
                scene.center,
                scene.zoom,
                &mut self.boss_hud,
            );
        }
        let geometry = geometry_started.elapsed();
        let submit_started = Instant::now();
        timed_flush(timer, || {
            // The current Macroquad window owns the graphics context.
            unsafe { get_internal_gl().flush() };
        });
        (geometry, submit_started.elapsed())
    }
}

fn timed_flush(timer: Option<&mut gpu_profile::Timer>, flush: impl FnOnce()) {
    if let Some(timer) = timer {
        timer.begin();
        flush();
        timer.end();
    } else {
        flush();
    }
}

fn measured<T>(enabled: bool, render: impl FnOnce() -> T) -> (T, AllocationRecord) {
    if enabled {
        let (result, sample) = measure(render);
        (result, sample.total().into())
    } else {
        (render(), AllocationRecord::default())
    }
}

async fn measure_profile(
    scene: &Scene<'_>,
    graphics: &mut Graphics<'_>,
    mode: Option<MobCullingMode>,
) -> Profile {
    let mut culling = mode.map(|m| MobCullProfile::new(m, &scene.frame.state));
    let culling_setup_ms = culling.as_ref().map(|c| millis(c.validation_cpu()));
    let mut world_gpu = gpu_profile::Timer::new();
    let mut hud_gpu = gpu_profile::Timer::new();
    let mut world_gpu_samples = Vec::with_capacity(MEASURED_FRAMES);
    let mut hud_gpu_samples = Vec::with_capacity(MEASURED_FRAMES);
    let mut frames = Vec::with_capacity(MEASURED_FRAMES);

    for index in 0..(WARMUP_FRAMES + MEASURED_FRAMES) {
        let sample = index >= WARMUP_FRAMES;
        let (mouse_x, mouse_y) = mouse_position();
        let frame_started = Instant::now();
        let gl_before = graphics.gl_snapshot(sample);
        let world_timer = world_gpu.as_mut().filter(|_| sample);
        let (world_draw, world_allocations) = measured(sample, || {
            graphics.draw_world(scene, culling.as_mut(), world_timer)
        });
        let gl_between = graphics.gl_snapshot(sample);
        let hud_timer = hud_gpu.as_mut().filter(|_| sample);
        let ((hud_geometry, hud_submit), hud_allocations) =
            measured(sample, || graphics.draw_hud(scene, hud_timer));
        let gl_end = graphics.gl_snapshot(sample);
        let present_started = Instant::now();
        next_frame().await;
        let frame_ended = Instant::now();
        if !sample {
            continue;
        }

        if let Some(timer) = &mut world_gpu {
            timer.collect(&mut world_gpu_samples);
        }
        if let Some(timer) = &mut hud_gpu {
            timer.collect(&mut hud_gpu_samples);
        }
        frames.push(FrameSample {
            world_geometry_ms: millis(world_draw.geometry),
            hud_geometry_ms: millis(hud_geometry),
            world_submit_ms: millis(world_draw.submit),
            hud_submit_ms: millis(hud_submit),
            present_wait_ms: millis(frame_ended - present_started),
            frame_ms: millis(frame_ended - frame_started),
            cpu_before_present_ms: millis(present_started - frame_started),
            culling_ms: world_draw.culling.as_ref().map(|c| millis(c.selection_cpu)),
            culling_candidates: world_draw.culling.as_ref().map(|c| c.candidates),
            mobs_submitted: world_draw
                .culling
                .as_ref()
                .map_or(scene.submitted, |c| c.submitted),
            used_spatial_grid: world_draw.culling.is_some_and(|c| c.used_spatial_grid),
            mouse_position: [mouse_x, mouse_y],
            world_allocations,
            hud_allocations,
            world_gl: gl_between
                .zip(gl_before)
                .map(|(after, before)| after.delta_since(before)),
            hud_gl: gl_end
                .zip(gl_between)
                .map(|(after, before)| after.delta_since(before)),
        });
    }

    for _ in 0..MAX_DRAIN_FRAMES {
        let awaiting_world = world_gpu.is_some() && world_gpu_samples.len() < MEASURED_FRAMES;
        let awaiting_hud = hud_gpu.is_some() && hud_gpu_samples.len() < MEASURED_FRAMES;
        if !awaiting_world && !awaiting_hud {
            break;
        }
        next_frame().await;
        if let Some(timer) = &mut world_gpu {
            timer.collect(&mut world_gpu_samples);
        }
        if let Some(timer) = &mut hud_gpu {
            timer.collect(&mut hud_gpu_samples);
        }
    }

    let world_gpu_ms: Vec<_> = world_gpu_samples.into_iter().map(millis).collect();
    let hud_gpu_ms: Vec<_> = hud_gpu_samples.into_iter().map(millis).collect();
    let summary = summarize(&frames, &world_gpu_ms, &hud_gpu_ms);
    let mode = match mode {
        None => "production",
        Some(MobCullingMode::FullScan) => "full_scan",
        Some(MobCullingMode::SpatialGrid) => "spatial_grid",
    };
    Profile {
        mode,
        culling_setup_ms,
        frames,
        world_gpu_ms,
        hud_gpu_ms,
        summary,
    }
}

#[derive(Serialize)]
struct BackendReport {
    api: String,
    version: String,
    vendor: Option<String>,
    renderer: Option<String>,
}

fn backend_report() -> BackendReport {
    // The profile is entered after the window has created its context.
    let info = unsafe { get_internal_gl().quad_context.info() };
    let mut report = BackendReport {
        api: format!("{:?}", info.backend),
        version: info.gl_version_string,
        vendor: None,
        renderer: None,
    };
    #[cfg(all(target_os = "windows", target_pointer_width = "64"))]
    if info.backend == macroquad::window::miniquad::Backend::OpenGl {
        use macroquad::window::miniquad::gl::GL_VENDOR;

        const GL_RENDERER: u32 = 0x1F01;

        report.vendor = Some(gpu_profile::gl_string(GL_VENDOR));
        report.renderer = Some(gpu_profile::gl_string(GL_RENDERER));
    }
    report
}

#[derive(Serialize)]
struct MatrixReport {
    format_version: u32,
    render_backend: BackendReport,
    viewport: ViewportReport,
    settings: MatrixSettings,
    gl_assets: Option<GlMetrics>,
    gl_at_end: Option<GlMetrics>,
    scenes: Vec<SceneReport>,
}

#[derive(Serialize)]
struct ViewportReport {
    logical: [f32; 2],
    framebuffer: [f32; 2],
    dpi_scale: f32,
}

#[derive(Serialize)]
struct MatrixSettings {
    fixture_seed: u64,
    offscreen_mobs_per_scene: usize,
    warmup_frames_per_profile: usize,
    measured_frames_per_profile: usize,
    gpu_drain_frames_max: usize,
    model: &'static str,
    mob_visibility: &'static str,
    allocation_scope: &'static str,
    gpu_timer_scope: &'static str,
    texture_residency_scope: &'static str,
}

#[derive(Serialize)]
struct SceneReport {
    role: &'static str,
    zoom: &'static str,
    zoom_factor: f32,
    tiers: Tiers,
    vfx_enabled: bool,
    minimap_enabled: Option<bool>,
    mobs_requested_visible: usize,
    mobs_visible: usize,
    mobs_submitted: usize,
    mobs_total: usize,
    mob_tier_counts: [usize; 18],
    effects: EffectCounts,
    culling_oracle: MobCullingAudit,
    profiles: Vec<Profile>,
}

pub(crate) async fn run(output: &Path, recorder: Option<&Recorder>) -> io::Result<()> {
    let initial_gl = recorder.map(Recorder::snapshot);
    let fonts = GameFonts::load();
    let textures = GameTextures::load().await;
    let mut graphics = Graphics {
        director_hud: DirectorHudCache::default(),
        boss_hud: BossHudCache::default(),
        fonts: &fonts,
        textures: &textures,
        recorder,
    };
    let gl_assets = graphics
        .gl_snapshot(true)
        .zip(initial_gl)
        .map(|(after, before)| after.delta_since(before));
    let viewport = vec2(screen_width(), screen_height());
    let (fb_width, fb_height) = macroquad::window::miniquad::window::screen_size();
    let center = vec2(MAP_WIDTH * 0.5, MAP_HEIGHT * 0.5);
    let mut report = MatrixReport {
        format_version: 1,
        render_backend: backend_report(),
        viewport: ViewportReport {
            logical: viewport.to_array(),
            framebuffer: [fb_width, fb_height],
            dpi_scale: screen_dpi_scale(),
        },
        settings: MatrixSettings {
            fixture_seed: FIXTURE_SEED,
            offscreen_mobs_per_scene: OFFSCREEN_MOBS,
            warmup_frames_per_profile: WARMUP_FRAMES,
            measured_frames_per_profile: MEASURED_FRAMES,
            gpu_drain_frames_max: MAX_DRAIN_FRAMES,
            model: "immutable game-world fixtures with live renderer and HUD animation; no game ticks",
            mob_visibility: "mob center inside the unpadded viewport; submitted count uses actual renderer bounds",
            allocation_scope: "process-wide Rust allocator requests within each pass's geometry and submission; excludes present and report bookkeeping",
            gpu_timer_scope: "OpenGL elapsed queries around flush only for each pass; HUD glyph uploads in geometry are counted in GL traffic but outside the timer",
            texture_residency_scope: "logical texture bytes on GL allocations observed since recorder install; excludes GPU driver overhead and textures already present",
        },
        gl_assets,
        gl_at_end: None,
        scenes: Vec::with_capacity(108),
    };
    println!(
        "Render matrix: {} {} ({} × {} framebuffer)",
        report.render_backend.api, report.render_backend.version, fb_width, fb_height
    );
    if let Some(assets) = gl_assets {
        println!(
            "Assets uploaded {} bytes, GL tracked resident {} bytes",
            assets.texture_upload_bytes, assets.resident_texture_bytes
        );
    }

    for (zoom_name, zoom) in ZOOMS {
        let half = viewport / (2.0 * zoom);
        let effect_on = Effects::populated(center, half * 0.7);
        let effect_off = Effects::default();
        for requested in VISIBLE_MOBS {
            for tiers in [Tiers::Single, Tiers::Mixed] {
                let world = fixture(viewport, zoom, center, requested, tiers)?;
                let mobs_visible = world
                    .mobs
                    .iter()
                    .filter(|mob| (mob.pos - center).abs().cmple(half).all())
                    .count();
                if mobs_visible != requested || world.mobs.len() != requested + OFFSCREEN_MOBS {
                    return Err(io::Error::other(
                        "fixture disagrees with requested visible and total mob counts",
                    ));
                }
                let mut mob_tier_counts = [0; 18];
                for mob in world.mobs.iter() {
                    mob_tier_counts[usize::from(mob.tier - 1)] += 1;
                }
                let clock = GameClock::from_world(&world);
                let presentation = crate::window_presentation::PresentationState::default();
                let state = world.match_view();
                let oracle = audit_mob_culling(
                    &state,
                    center,
                    zoom,
                    viewport,
                    measure_hero_label_extent(&state, &fonts),
                );
                if !oracle.grid_available
                    || !oracle.same_order
                    || !oracle.matches_scalar_oracle
                    || oracle.padding_misses != 0
                {
                    return Err(io::Error::other(format!(
                        "Culling audit failed at {zoom_name}, {requested} visible mobs: {oracle:?}"
                    )));
                }

                for (vfx_enabled, effects) in [(false, &effect_off), (true, &effect_on)] {
                    for minimap in [Some(false), Some(true), None] {
                        let role = if minimap.is_some() {
                            "director"
                        } else {
                            "boss"
                        };
                        let mut frame = presentation.authority_frame(&world);
                        frame.effects = effects.view();
                        let scene = Scene {
                            frame,
                            clock: &clock,
                            center,
                            viewport,
                            zoom,
                            minimap,
                            submitted: oracle.submitted,
                        };
                        let modes: &[_] = if zoom_name == "near" && minimap.is_some() {
                            if report.scenes.len() % 2 == 0 {
                                &[
                                    None,
                                    Some(MobCullingMode::FullScan),
                                    Some(MobCullingMode::SpatialGrid),
                                ]
                            } else {
                                &[
                                    None,
                                    Some(MobCullingMode::SpatialGrid),
                                    Some(MobCullingMode::FullScan),
                                ]
                            }
                        } else {
                            &[None]
                        };
                        let mut profiles = Vec::with_capacity(modes.len());
                        for &mode in modes {
                            profiles.push(measure_profile(&scene, &mut graphics, mode).await);
                        }
                        let mobs_submitted = profiles[0].frames[0].mobs_submitted;
                        for p in &profiles {
                            if let Some(sample) = p
                                .frames
                                .iter()
                                .find(|s| s.mobs_submitted != oracle.submitted)
                            {
                                return Err(io::Error::other(format!(
                                    "{} submitted {}, oracle {}, zoom {}, visible {}, viewport {:?} now {} x {}",
                                    p.mode,
                                    sample.mobs_submitted,
                                    oracle.submitted,
                                    zoom,
                                    mobs_visible,
                                    viewport,
                                    screen_width(),
                                    screen_height()
                                )));
                            }
                        }
                        if viewport != vec2(screen_width(), screen_height()) {
                            return Err(io::Error::other(
                                "viewport changed during the render profile",
                            ));
                        }
                        report.scenes.push(SceneReport {
                            role,
                            zoom: zoom_name,
                            zoom_factor: zoom,
                            tiers,
                            vfx_enabled,
                            minimap_enabled: minimap,
                            mobs_requested_visible: requested,
                            mobs_visible,
                            mobs_submitted,
                            mobs_total: world.mobs.len(),
                            mob_tier_counts,
                            effects: effects.counts(),
                            culling_oracle: oracle.clone(),
                            profiles,
                        });
                    }
                }
                println!(
                    "Completed {} scenes ({zoom_name}, {} visible mobs, {})",
                    report.scenes.len(),
                    requested,
                    match tiers {
                        Tiers::Single => "single",
                        Tiers::Mixed => "mixed",
                    }
                );
            }
        }
    }

    report.gl_at_end = graphics.gl_snapshot(true);
    let bytes = serde_json::to_vec(&report).map_err(io::Error::other)?;
    crate::core::atomic_file::write(output, &bytes)
}
