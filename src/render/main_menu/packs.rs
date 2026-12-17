//! Mob artwork is a local display preference. The simulated world never sees it.
use super::{GameFonts, GameTextures, MainMenu, contains};
use macroquad::prelude::*;

fn caption(id: u8) -> &'static str {
    match id {
        1 => "Эскиз: 9 замен на базе «Театра»",
        2 => "Кабаре: полный набор (как v1)",
        3 => "Кабаре: обновлён тир 13",
        4 => "Печать Директора",
        5 => "Чёткие силуэты",
        6 => "Материалы и свет",
        7 => "Маг в винной мантии",
        8 => "Пять новых характеров",
        9 => "Новые образы всех 18 тиров",
        _ => "Облик мобов",
    }
}

fn arrow(rect: Rect, sign: f32, mouse: (f32, f32)) -> bool {
    let hover = contains(rect, mouse.0, mouse.1);
    let accent = if hover {
        GOLD
    } else {
        Color::from_hex(0xe9bc73)
    };
    let fill = if hover { 0x442333 } else { 0x241a2c };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, Color::from_hex(fill));
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.2, accent);
    let center = rect.center();
    for dy in [-6., 6.] {
        draw_line(
            center.x - sign * 3.,
            center.y + dy,
            center.x + sign * 3.,
            center.y,
            2.,
            accent,
        );
    }
    hover && is_mouse_button_pressed(MouseButton::Left)
}

impl MainMenu {
    pub(super) fn draw_mob_packs(
        &mut self,
        fonts: &GameFonts,
        textures: &mut GameTextures,
        rect: Rect,
    ) {
        let compact = rect.h < 52.;
        let y = rect.center().y;
        let right = rect.x + rect.w;
        draw_rectangle(rect.x, rect.y, rect.w, rect.h, Color::from_hex(0x0c0e1c));
        draw_rectangle_lines(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            1.,
            Color::from_hex(0x544052),
        );
        let mouse = mouse_position();
        let keyboard = !self.editing_nickname && self.rebinding.is_none();
        if textures.mob_pack_version() != 0 {
            let back = arrow(
                Rect::new(rect.x + 5., rect.y + 5., 36., rect.h - 10.),
                -1.,
                mouse,
            ) || (keyboard && is_key_pressed(KeyCode::Left));
            let forward = arrow(
                Rect::new(right - 41., rect.y + 5., 36., rect.h - 10.),
                1.,
                mouse,
            ) || (keyboard && is_key_pressed(KeyCode::Right));
            if back != forward && textures.cycle_mob_pack(back) {
                self.settings.mob_pack = textures.mob_pack_selection();
                self.save_settings();
            }
        }
        let version = textures.mob_pack_version();
        let selected = if version == 0 {
            "Базовый набор".to_owned()
        } else if textures.mob_pack_selection() == 0 {
            format!("Последние · v{version}")
        } else {
            format!("v{version}")
        };
        let x = rect.x + 56.;
        let caption = textures
            .mob_pack_warning()
            .unwrap_or_else(|| caption(version));
        let preview = if rect.w >= 500. {
            3
        } else if rect.w >= 370. {
            1
        } else {
            0
        };
        let available = (rect.w - 112. - 49. * preview as f32).max(1.);
        let title = format!("ОБЛИК МОБОВ    /    {selected}");
        let size = 13. * (available / fonts.measure_heading(&title, 13.).width).min(1.);
        fonts.draw_heading(
            &title,
            x,
            if compact { y + 4. } else { y - 3. },
            size,
            Color::from_hex(0xffda94),
        );
        if !compact {
            let size = 11. * (available / fonts.measure_heading(caption, 11.).width).min(1.);
            fonts.draw_heading(caption, x, y + 16., size, LIGHTGRAY);
        }
        // T03, T13 and T17 expose even the subtle single-tier v3/v7 revisions.
        for (index, tier) in [3, 13, 17].into_iter().take(preview).enumerate() {
            if let Some(texture) = textures.get_mob_texture(tier, 0) {
                let max = (rect.h - 12.).min(44.);
                let size = vec2(texture.width(), texture.height());
                let size = size * (max / size.x.max(size.y));
                let cx = right - 76. - 49. * (preview - 1 - index) as f32;
                draw_texture_ex(
                    texture,
                    cx - size.x * 0.5,
                    y - size.y * 0.5,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(size),
                        ..Default::default()
                    },
                );
            }
        }
    }
}
