use std::borrow::Cow;
#[cfg(any(feature = "allocation-profile", test))]
use std::time::{Duration, Instant};

use macroquad::prelude::*;
#[cfg(any(feature = "allocation-profile", test))]
use serde::Serialize;

#[cfg(any(feature = "allocation-profile", test))]
use crate::core::spatial_grid::SpatialGrid;
#[cfg(any(feature = "allocation-profile", test))]
use crate::ecs::world::MatchView;
use crate::ecs::mobs::VisibleMobRef;
#[cfg(any(feature = "allocation-profile", test))]
use crate::ecs::mobs::VisibleMobs;
#[cfg(any(feature = "allocation-profile", test))]
use crate::render::{font::GameFonts, sprites::mob_sprite_dimensions};

const VIEW_MARGIN: f32 = 90.0;
const MOB_MARGIN: f32 = 15.0;
pub(super) const HERO_LABEL_SIZE: f32 = 11.0;

#[derive(Clone, Copy)]
pub(super) struct ViewBounds {
    pub min: Vec2,
    pub max: Vec2,
}

impl ViewBounds {
    pub fn for_submission(center: Vec2, zoom: f32, screen: Vec2) -> Self {
        let half_size = screen / (2.0 * zoom.max(0.15)) + Vec2::splat(VIEW_MARGIN);
        Self {
            min: center - half_size,
            max: center + half_size,
        }
    }

    #[inline]
    pub fn overlaps_radius(self, pos: Vec2, radius: f32) -> bool {
        pos.x + radius >= self.min.x
            && pos.x - radius <= self.max.x
            && pos.y + radius >= self.min.y
            && pos.y - radius <= self.max.y
    }

    #[inline]
    pub fn submits(self, pos: Vec2, radius: f32) -> bool {
        self.overlaps_radius(pos, radius + MOB_MARGIN)
    }

    #[cfg(any(feature = "allocation-profile", test))]
    fn overlaps(self, other: Self) -> bool {
        self.max.cmpge(other.min).all() && self.min.cmple(other.max).all()
    }

    #[cfg(any(feature = "allocation-profile", test))]
    fn grid_query(self, padding: f32) -> Option<Self> {
        // Account for rounding in the position +/- radius test at cell edges.
        let min = Vec2::new(
            (self.min.x.next_down() - padding).next_down(),
            (self.min.y.next_down() - padding).next_down(),
        );
        let max = Vec2::new(
            (self.max.x.next_up() + padding).next_up(),
            (self.max.y.next_up() + padding).next_up(),
        );
        (min.is_finite() && max.is_finite()).then_some(Self { min, max })
    }
}

#[cfg(any(feature = "allocation-profile", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MobCullingMode {
    FullScan,
    SpatialGrid,
}

#[cfg(any(feature = "allocation-profile", test))]
pub(crate) struct MobCullingMetrics {
    pub selection_cpu: Duration,
    pub candidates: usize,
    pub submitted: usize,
    pub used_spatial_grid: bool,
}

/// The benchmark compares the two selectors on the same immutable fixture.
/// A proof for its CSR index and maximum radius is only valid for these borrows.
#[cfg(any(feature = "allocation-profile", test))]
pub(crate) struct MobCullProfile<'a> {
    mode: MobCullingMode,
    mobs: &'a VisibleMobs,
    grid: &'a SpatialGrid,
    grid_padding: Option<f32>,
    validation_cpu: Duration,
    selected: Vec<usize>,
}

#[cfg(any(feature = "allocation-profile", test))]
impl<'a> MobCullProfile<'a> {
    pub(crate) fn new(mode: MobCullingMode, world: &MatchView<'a>) -> Self {
        let start = Instant::now();
        let grid_padding = if world.spatial_grid.covers_slice(world.mobs.positions(), |&pos| pos) {
            world.mobs.radii().iter().try_fold(0.0_f32, |maximum, &radius| {
                let padding = radius + MOB_MARGIN;
                padding.is_finite().then(|| maximum.max(padding))
            })
        } else {
            None
        };
        let validation_cpu = start.elapsed();
        Self {
            mode,
            mobs: world.mobs,
            grid: world.spatial_grid,
            grid_padding,
            validation_cpu,
            selected: Vec::new(),
        }
    }

    pub(crate) fn set_mode(&mut self, mode: MobCullingMode) {
        self.mode = mode;
    }

    pub(crate) fn validation_cpu(&self) -> Duration {
        self.validation_cpu
    }

    pub(super) fn select(&mut self, world: &MatchView<'_>, view: ViewBounds) -> MobCullingMetrics {
        let start = Instant::now();
        self.selected.clear();
        let use_grid = self.mode == MobCullingMode::SpatialGrid
            && std::ptr::eq(world.mobs, self.mobs)
            && std::ptr::eq(world.spatial_grid, self.grid);
        let query = if use_grid {
            self.grid_padding
                .and_then(|padding| view.grid_query(padding))
        } else {
            None
        };
        let mut candidates = 0;
        if let Some(query) = query {
            self.grid.query_aabb_unique(query.min, query.max, |index| {
                candidates += 1;
                if view.submits(world.mobs.positions()[index], world.mobs.radii()[index]) {
                    self.selected.push(index);
                }
            });
            // The two passes rely on slice order for overlapping transparent draws.
            self.selected.sort_unstable();
        } else {
            candidates = world.mobs.len();
            self.selected.extend(
                world
                    .mobs.positions().iter().zip(world.mobs.radii())
                    .enumerate()
                    .filter_map(|(index, (&pos, &radius))| view.submits(pos, radius).then_some(index)),
            );
        }
        MobCullingMetrics {
            selection_cpu: start.elapsed(),
            candidates,
            submitted: self.selected.len(),
            used_spatial_grid: query.is_some(),
        }
    }

    pub(super) fn selected(&self) -> &[usize] {
        &self.selected
    }
}

#[cfg(any(feature = "allocation-profile", test))]
#[derive(Clone, Debug, Serialize)]
pub(crate) struct MobCullingAudit {
    pub grid_available: bool,
    pub same_order: bool,
    pub matches_scalar_oracle: bool,
    pub submitted: usize,
    pub bounds_visible: usize,
    pub padding_misses: usize,
    pub minimum_padding_slack: Option<f32>,
}

pub(super) fn hero_enrage_label(mob: VisibleMobRef<'_>) -> Cow<'static, str> {
    if mob.hero_enrage_timer > 0.0 {
        Cow::Owned(format!("ярость через {:.0}", mob.hero_enrage_timer.ceil()))
    } else {
        Cow::Borrowed("ЯРОСТЬ!")
    }
}

#[cfg(any(feature = "allocation-profile", test))]
pub(crate) fn measure_hero_label_extent(world: &MatchView<'_>, fonts: &GameFonts) -> Vec2 {
    world
        .mobs
        .iter()
        .filter(|mob| mob.is_hero)
        .fold(Vec2::ZERO, |maximum, mob| {
            let label = hero_enrage_label(mob);
            let metrics = fonts.measure_heading(&label, HERO_LABEL_SIZE);
            // Include glyph overhang in addition to the measured advances.
            let extent = Vec2::new(
                metrics.width * 0.5 + HERO_LABEL_SIZE,
                metrics.offset_y.max(metrics.height - metrics.offset_y) + 1.0,
            );
            maximum.max(extent)
        })
}

/// Conservative, animation-wide bounds for the two mob draw passes. Both textured
/// and fallback silhouettes are covered. Independent world effects have their own passes.
#[cfg(any(feature = "allocation-profile", test))]
fn mob_draw_extents(
    mob: VisibleMobRef<'_>,
    boss_pos: Vec2,
    zoom: f32,
    hero_label_extent: Vec2,
) -> (Vec2, Vec2) {
    let (width, height) = mob_sprite_dimensions(mob);
    let radius = mob.radius.max(0.0);
    let bob = match mob.tier {
        1 | 5 => 2.0,
        3 => 3.0,
        _ => 0.0,
    };
    let dancing = mob.pos.distance_squared(boss_pos) < 520.0 * 520.0;
    let bob = bob + if dancing { 4.5 } else { 0.0 };
    // For any |rotation| <= 0.24, |cos| <= 1 and |sin| <= 0.24.
    let sin_limit = if dancing { 0.24 } else { 0.0 };
    let sprite = Vec2::new(
        width * 0.5 + sin_limit * (height * 0.5 + bob),
        height * 0.5 + bob + sin_limit * width * 0.5,
    );
    let sprite = sprite + crate::render::mob_hits::HitPose::bounds(sin_limit);
    let mut extent = sprite.max(Vec2::splat(1.0));
    let mut upper = sprite.y;
    // Textured shadow, fallback silhouette and fallback shadow.
    let mut lower = sprite.y.max(radius * 1.18);
    extent.x = extent.x.max(radius * if mob.is_hero { 1.35 } else { 1.15 });
    let fallback = match mob.tier {
        1 => 20.0,
        2 => 22.0,
        3 => 27.0,
        4 => 30.0,
        17 | 18 => {
            lower = lower.max(radius * 1.25);
            (radius + 6.5).max(radius * 1.2)
        }
        _ => 22.0,
    };
    // Procedural fallback is stationary. The shoulder fan was covered above.
    extent.x = extent.x.max(fallback);
    upper = upper.max(fallback);
    lower = lower.max(fallback);

    match mob.tier {
        4 => upper = upper.max(31.0), // Golem HP bar outline.
        5 if zoom >= 0.5 => upper = upper.max(height * 0.5 + 8.5), // Fuse sparks.
        8 => {
            extent.x = extent.x.max(31.5);
            upper = upper.max(43.5); // Reaper HP bar outline.
        }
        _ => {}
    }
    if zoom >= 0.5 && mob.id % 3 == 0 && mob.pos.distance_squared(boss_pos) < 280.0 * 280.0 {
        upper = upper.max(height * 0.5 + 16.7); // Jazz note, including its stem.
    }
    if mob.is_elite {
        let aura = radius * 1.35 + 4.0;
        extent.x = extent.x.max(aura);
        upper = upper.max(aura).max(height * 0.5 + 10.0);
        lower = lower.max(aura);
    }
    if mob.status.is_frozen() || mob.status.burn_timer > 0.0 || mob.status.poison_timer > 0.0 {
        let status = radius + 4.5;
        extent.x = extent.x.max(status);
        upper = upper.max(status);
        lower = lower.max(status);
    }
    if mob.is_hero {
        extent.x = extent.x.max(56.5).max(hero_label_extent.x);
        upper = upper.max(radius + 27.0 + hero_label_extent.y);
        if mob.hero_enrage_timer <= 0.0 {
            let aura = radius + 13.5;
            extent.x = extent.x.max(aura);
            upper = upper.max(aura);
            lower = lower.max(aura);
        }
    }
    (vec2(extent.x, upper), vec2(extent.x, lower))
}

/// Run outside timed frames. Bounds-visible includes a mob if its conservative
/// raster envelope intersects the actual camera, without the submission margin.
#[cfg(any(feature = "allocation-profile", test))]
pub(crate) fn audit_mob_culling(
    world: &MatchView<'_>,
    cam_pos: Vec2,
    cam_zoom: f32,
    viewport_size: Vec2,
    hero_label_extent: Vec2,
) -> MobCullingAudit {
    let submission = ViewBounds::for_submission(cam_pos, cam_zoom, viewport_size);
    let viewport_half = viewport_size / (2.0 * cam_zoom);
    let viewport = ViewBounds {
        min: cam_pos - viewport_half,
        max: cam_pos + viewport_half,
    };
    let mut search = MobCullProfile::new(MobCullingMode::FullScan, world);
    let full = search.select(world, submission);
    let full_indices = search.selected().to_vec();
    search.set_mode(MobCullingMode::SpatialGrid);
    let grid = search.select(world, submission);

    let mut oracle_indices = Vec::new();
    let mut bounds_visible = 0;
    let mut padding_misses = 0;
    let mut minimum_slack = f32::INFINITY;
    let boss_pos = world.bosses.boss_pos[0];
    for (index, mob) in world.mobs.iter().enumerate() {
        let radius = Vec2::splat(mob.radius + MOB_MARGIN);
        let in_submission = submission.overlaps(ViewBounds {
            min: mob.pos - radius,
            max: mob.pos + radius,
        });
        if in_submission {
            oracle_indices.push(index);
        }
        let (before, after) = mob_draw_extents(mob, boss_pos, cam_zoom, hero_label_extent);
        let available_before = viewport.min - submission.min + radius;
        let available_after = submission.max - viewport.max + radius;
        minimum_slack = minimum_slack
            .min((available_before - after).min_element())
            .min((available_after - before).min_element());
        if viewport.overlaps(ViewBounds {
            min: mob.pos - before,
            max: mob.pos + after,
        }) {
            bounds_visible += 1;
            padding_misses += usize::from(!in_submission);
        }
    }
    MobCullingAudit {
        grid_available: grid.used_spatial_grid,
        same_order: full_indices == search.selected(),
        matches_scalar_oracle: full_indices == oracle_indices,
        submitted: full.submitted,
        bounds_visible,
        padding_misses,
        minimum_padding_slack: minimum_slack.is_finite().then_some(minimum_slack),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::world::MobEntity;
    use crate::content::mobs::get_mob_base_stats;
    use crate::ecs::world::World;

    #[test]
    fn grid_keeps_tangent_mobs_and_preserves_slice_order() {
        let mut world = World::seeded(0, true);
        let center = Vec2::splat(512.0);
        let screen = Vec2::splat(200.0);
        let bounds = ViewBounds::for_submission(center, 1.0, screen);
        let positions = [
            vec2(bounds.max.x + 175.0, center.y),
            vec2(center.x, bounds.max.y + 30.0),
            vec2(bounds.min.x - 25.0, center.y),
            vec2(center.x, bounds.min.y - 35.0),
            vec2(bounds.max.x + 175.0 + 0.25, center.y),
        ];
        for (index, (position, radius)) in positions
            .into_iter()
            .zip([160.0, 15.0, 10.0, 20.0, 160.0])
            .enumerate()
        {
            let mut mob = MobEntity::new_test(10 - index, position, 1);
            mob.radius = radius;
            world.mobs.push(mob);
        }
        world.rebuild_spatial_grid();
        let presentation = crate::window_presentation::PresentationState::default();
        let frame = presentation.authority_frame(&world);
        let mut search = MobCullProfile::new(MobCullingMode::SpatialGrid, &frame.state);
        assert!(search.select(&frame.state, bounds).used_spatial_grid);
        assert_eq!(search.selected(), &[0, 1, 2, 3]);
        let audit = audit_mob_culling(&frame.state, center, 1.0, screen, Vec2::ZERO);
        assert!(audit.same_order && audit.matches_scalar_oracle);
    }

    #[test]
    fn grid_rejects_an_unindexed_or_stale_mob_slice() {
        let mut world = World::seeded(0, true);
        world
            .mobs
            .push(MobEntity::new_test(1, Vec2::splat(900.0), 1));
        world.rebuild_spatial_grid();
        for pos in [Vec2::splat(500.0), Vec2::splat(-900.0)] {
            world.mobs.positions_mut()[0] = pos;
            let presentation = crate::window_presentation::PresentationState::default();
        let frame = presentation.authority_frame(&world);
            let mut search = MobCullProfile::new(MobCullingMode::SpatialGrid, &frame.state);
            let count = search.select(
                &frame.state,
                ViewBounds::for_submission(pos, 1.0, Vec2::splat(10.0)),
            );
            assert!(!count.used_spatial_grid);
            assert_eq!(search.selected(), &[0]);
        }
    }

    #[test]
    fn viewport_margin_covers_all_tiers_and_mob_effects() {
        let center = Vec2::splat(1000.0);
        let screen = Vec2::splat(200.0);
        let hero_label = vec2(84.0, 12.0);
        let mut world = World::seeded(0, true);
        world.bosses.boss_pos[0] = center;
        for tier in 1..=18 {
            let mut mob = MobEntity::new_test(3 * usize::from(tier), center, tier);
            mob.radius = get_mob_base_stats(tier).base_rad;
            mob.is_hero = tier >= 17;
            world.mobs.push(mob.clone());
            mob.is_elite = true;
            mob.radius = if mob.is_hero {
                160.0
            } else {
                mob.radius * 1.25
            };
            mob.status.burn_timer = 1.0;
            if tier == 18 {
                world.mobs.push(mob.clone());
                mob.pos.x = center.x + 50.0 + 220.0;
            }
            world.mobs.push(mob);
        }
        world.rebuild_spatial_grid();
        let presentation = crate::window_presentation::PresentationState::default();
        let frame = presentation.authority_frame(&world);
        let audit = audit_mob_culling(&frame.state, center, 2.0, screen, hero_label);
        assert_eq!(audit.bounds_visible, 37);
        assert_eq!(audit.padding_misses, 0);
        assert!(audit.minimum_padding_slack.unwrap() >= 45.0);
        assert!(audit.grid_available && audit.same_order && audit.matches_scalar_oracle);
    }
}
