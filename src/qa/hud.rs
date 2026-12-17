//! The QA viewport adapter for the *same* cards, inventory, health and minimap.
//! Compiled under render::ui::director, not linked into a regular player build.
use super::*;

#[derive(Copy, Clone)]
pub(super) struct HudInput {
    pub mouse: Vec2,
    pub left: bool,
    pub right: bool,
    pub shift: bool,
    pub over_map: bool,
    pub blocked: bool,
    pub denied: Option<&'static str>,
}

impl DirectorHudCache {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn embedded(
        &mut self,
        frame: &RenderFrame<'_>,
        clock: &GameClock,
        fonts: &GameFonts,
        center: Vec2,
        zoom: f32,
        textures: &GameTextures,
        muted: bool,
        area: Rect,
        mouse: Vec2,
        left: bool,
        right: bool,
        shift: bool,
        blocked: bool,
    ) -> (UiInteraction, Option<&'static str>) {
        let size = vec2(area.w, area.h);
        let view = HudViewport::director(size);
        let blocked = blocked || !area.contains(mouse);
        let local = mouse - vec2(area.x, area.y);
        let over_map = !blocked && crate::render::ui::director_minimap_rect(size).contains(local);
        self.qa = Some(HudInput {
            mouse: if blocked {
                Vec2::splat(-999.)
            } else {
                local / view.scale
            },
            left: left && !blocked,
            right: right && !blocked,
            shift,
            over_map,
            blocked,
            denied: None,
        });
        // Offset the HUD without scaling the world or modifying global input.
        // Use positive Y zoom on the window framebuffer. from_display_rect
        // has the opposite sign and would mirror the HUD relative to clicks.
        let window = vec2(screen_width(), screen_height());
        let camera = Camera2D {
            target: window * 0.5 - vec2(area.x, area.y),
            zoom: Vec2::splat(2.) / window,
            ..Default::default()
        };
        debug_assert!(camera.world_to_screen(Vec2::ZERO).distance(area.point()) < 0.01);
        set_camera(&camera);
        let ui = with_hud_scale(view.scale, || {
            draw_director_hud(
                frame, clock, fonts, center, zoom, textures, muted, "", true, view, self,
            )
        });
        set_default_camera();
        (ui, self.qa.take().and_then(|q| q.denied))
    }
}
