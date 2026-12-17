use macroquad::prelude::*;
use crate::content::passives::get_passive_def;
use crate::content::weapons::get_weapon_def;
use crate::core::time::GameClock;
use crate::ecs::components::inventory::{PassiveSlot, PassiveType, WeaponSlot, WeaponType};
use crate::ecs::world::{MatchView};
use crate::window_presentation::{RenderFrame};
use crate::render::font::GameFonts;
use crate::render::textures::GameTextures;

mod boss;
mod feedback;
mod vitals;
pub(crate) use feedback::draw_floaters;

pub(crate) fn reset_health(boss: &mut BossHudCache, director: &mut DirectorHudCache) {
    boss.vitals = vitals::Vitals::default();
    director.vitals = vitals::Vitals::default();
}
fn count_live_structures(
    structures: &crate::ecs::structures::StructureTable,
    matches_kind: impl Fn(u8) -> bool,
) -> usize {
    structures.structure_type.iter().zip(structures.health.iter())
        .filter(|(kind, hp)| matches_kind(**kind) && hp.is_alive())
        .count()
}

fn first_active_obelisk_slot(structures: &crate::ecs::structures::StructureTable) -> Option<usize> {
    structures.structure_type.iter().zip(structures.is_active.iter())
        .position(|(&kind, &active)| kind == crate::content::structures::STRUCTURE_OBELISK && active)
}

mod data;
mod director;
mod minimap;
mod panels;
mod shapes;
use shapes::{draw_circle, draw_circle_lines};
use minimap::{MinimapControl, draw_minimap};
use panels::*;
pub(crate) use boss::{BossHudCache, boss_hud_blocks_pointer, render_boss_ui};
pub(crate) use director::DirectorHudCache;
pub(crate) use minimap::minimap_target;

#[derive(Clone, Copy)]
struct HudViewport {
    size: Vec2,
    scale: f32,
}

impl HudViewport {
    fn unscaled() -> Self {
        Self { size: vec2(screen_width(), screen_height()), scale: 1.0 }
    }

    fn director(size: Vec2) -> Self {
        let size = size.max(Vec2::ONE);
        let scale = (size.x / 960.0).min(size.y / 540.0).min(1.0);
        Self { size: size / scale, scale }
    }

    fn mouse(self) -> (f32, f32) {
        let (x, y) = crate::camera_input::hud_mouse();
        (x / self.scale, y / self.scale)
    }

    fn sidebar_offset(self) -> f32 {
        if self.size.x < 1180.0 { 204.0 } else { 0.0 }
    }

    fn tooltip(self, draw: impl FnOnce(Vec2, f32)) {
        let window = self.size * self.scale;
        let detail_scale = (window.x / 480.0).min(window.y / 300.0).min(1.0);
        let ratio = detail_scale / self.scale;
        with_hud_scale(ratio, || draw(window / detail_scale, ratio.recip()))
    }
}

fn with_hud_scale<T>(scale: f32, draw: impl FnOnce() -> T) -> T {
    if scale == 1.0 {
        return draw();
    }
    let matrix = Mat4::from_scale(vec3(scale, scale, 1.0));
    // On Macroquad's window thread; release the GL borrow before issuing any draw calls.
    unsafe { get_internal_gl().quad_gl.push_model_matrix(matrix) };
    let result = draw();
    unsafe { get_internal_gl().quad_gl.pop_model_matrix() };
    result
}

pub(crate) fn render_director_ui(
    frame: &RenderFrame<'_>,
    clock: &GameClock,
    fonts: &GameFonts,
    cam_pos: Vec2,
    cam_zoom: f32,
    textures: &GameTextures,
    is_muted: bool,
    current_track: &str,
    show_minimap: bool,
    cache: &mut DirectorHudCache,
) -> UiInteraction {
    draw_floaters(frame, fonts, cam_pos, cam_zoom, false);
    let viewport = HudViewport::director(vec2(screen_width(), screen_height()));
    with_hud_scale(viewport.scale, || director::draw_director_hud(
        frame, clock, fonts, cam_pos, cam_zoom, textures, is_muted, current_track,
        show_minimap, viewport, cache,
    ))
}

/// Результат взаимодействия с экранным интерфейсом
#[derive(Default, Debug)]
pub struct UiInteraction {
    pub open_dossier_tier: Option<u8>,
    pub open_item_inspection: Option<crate::render::item_dossier::ItemInspectionTarget>,
    pub direct_summon_tier: Option<u8>,
    pub direct_summon_max_tier: Option<u8>,
    pub upgrade_grade: Option<u8>,
    pub upgrade_grade_max: Option<u8>,
    pub clicked_pause: bool,
    pub clicked_codex: bool,
    pub clicked_sound_toggle: bool,
    pub clicked_next_track: bool,
    pub set_mob_page: Option<u8>,
    pub altar_tier: Option<u8>,
    pub is_mouse_over_ui: bool,
    pub start_altar_placement: bool,
    pub start_wall_placement: bool,
    pub chosen_perk: Option<crate::ecs::components::inventory::PerkChoice>,
    pub chosen_perk_index: Option<u8>,
    pub toggle_control_scheme: bool,
}
/// Процедурная отрисовка пиксельного навесного замка (Pixel Padlock)
/// Латунная дужка, металлический корпус и замочная скважина (GPL-3.0 совместимо, процедурный пиксель-арт)
pub fn draw_pixel_lock(x: f32, y: f32, color: Color) {
    let shackle_color = Color::new(color.r * 0.9 + 0.1, color.g * 0.9 + 0.1, color.b * 0.9 + 0.1, color.a);
    // Дужка замка (U-образная дуга)
    draw_line(x + 2.0, y + 1.0, x + 6.0, y + 1.0, 1.2, shackle_color);
    draw_line(x + 2.0, y + 1.0, x + 2.0, y + 4.5, 1.2, shackle_color);
    draw_line(x + 6.0, y + 1.0, x + 6.0, y + 4.5, 1.2, shackle_color);

    // Корпус замка (8x7 пикселей)
    draw_rectangle(x, y + 4.0, 8.5, 7.0, color);
    draw_rectangle_lines(x, y + 4.0, 8.5, 7.0, 1.0, Color::new(color.r * 0.45, color.g * 0.45, color.b * 0.45, color.a));

    // Замочная скважина
    let hole_col = Color::new(0.08, 0.05, 0.08, color.a);
    draw_circle(x + 4.25, y + 6.5, 1.0, hole_col);
    draw_line(x + 4.25, y + 7.0, x + 4.25, y + 9.0, 1.0, hole_col);
}

/// Процедурная отрисовка крупного пиксельного замка (Pixel Padlock Large)
/// для красивой блокировки всей карточки моба и алтаря
pub fn draw_pixel_lock_large(cx: f32, cy: f32, color: Color) {
    let shackle_color = Color::new(color.r * 0.9 + 0.1, color.g * 0.9 + 0.1, color.b * 0.9 + 0.1, color.a);
    // Дужка замка (толстая U-образная)
    draw_line(cx - 6.0, cy - 8.0, cx + 6.0, cy - 8.0, 2.2, shackle_color);
    draw_line(cx - 6.0, cy - 8.0, cx - 6.0, cy - 1.0, 2.2, shackle_color);
    draw_line(cx + 6.0, cy - 8.0, cx + 6.0, cy - 1.0, 2.2, shackle_color);

    // Корпус замка (18x14 пикселей)
    draw_rectangle(cx - 9.0, cy - 1.0, 18.0, 14.0, color);
    draw_rectangle_lines(cx - 9.0, cy - 1.0, 18.0, 14.0, 1.2, Color::new(color.r * 0.45, color.g * 0.45, color.b * 0.45, color.a));

    // Замочная скважина
    let hole_col = Color::new(0.08, 0.05, 0.08, color.a);
    draw_circle(cx, cy + 3.5, 2.0, hole_col);
    draw_line(cx, cy + 3.5, cx, cy + 9.0, 1.8, hole_col);
}

/// Процедурная отрисовка пиксельной молнии (Pixel Lightning Spark)
pub fn draw_pixel_lightning(x: f32, y: f32, color: Color) {
    draw_line(x + 4.0, y, x + 1.0, y + 5.0, 1.5, color);
    draw_line(x + 1.0, y + 5.0, x + 5.0, y + 4.0, 1.2, color);
    draw_line(x + 5.0, y + 4.0, x + 2.0, y + 10.0, 1.5, color);
}

pub fn render_ui(
    frame: &RenderFrame<'_>,
    clock: &GameClock,
    fonts: &GameFonts,
    cam_pos: Vec2,
    cam_zoom: f32,
    textures: &GameTextures,
    is_muted: bool,
    current_track: &str,
    cache: &mut DirectorHudCache,
) -> UiInteraction {
    render_director_ui(frame, clock, fonts, cam_pos, cam_zoom, textures, is_muted, current_track, true, cache)
}

fn contains_rect(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.x && x <= rect.x + rect.w && y >= rect.y && y <= rect.y + rect.h
}

/// Actual screen-space footprint, including the compact HUD's sidebar offset.
pub(crate) fn director_minimap_rect(size: Vec2) -> Rect {
    let viewport = HudViewport::director(size);
    let rect = minimap::director_rect(viewport);
    Rect::new(rect.x * viewport.scale, rect.y * viewport.scale,
              rect.w * viewport.scale, rect.h * viewport.scale)
}

#[cfg(test)]
#[path = "ui/structures_contract.rs"]
mod structures_contract;
