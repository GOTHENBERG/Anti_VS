use super::*;

#[derive(Clone, Copy)]
pub(super) enum StructureMarker {
    Altar,
    Wall,
    ActiveObelisk,
    DormantObelisk,
}

pub(super) fn structure_markers(
    structures: &crate::ecs::structures::StructureTable,
) -> impl Iterator<Item = (Vec2, StructureMarker)> + '_ {
    use crate::content::structures::{STRUCTURE_OBELISK, STRUCTURE_WALL, is_altar_structure_type};
    structures.structure_type.iter().enumerate().filter_map(|(slot, &kind)| {
        let marker = match kind {
            k if is_altar_structure_type(k) && structures.health[slot].is_alive() => StructureMarker::Altar,
            STRUCTURE_WALL if structures.health[slot].is_alive() => StructureMarker::Wall,
            STRUCTURE_OBELISK if structures.is_active[slot] => StructureMarker::ActiveObelisk,
            STRUCTURE_OBELISK => StructureMarker::DormantObelisk,
            _ => return None,
        };
        Some((structures.pos[slot], marker))
    })
}

const MINIMAP_COLS: usize = 92;
const MINIMAP_ROWS: usize = 62;

fn minimap_density(positions: impl Iterator<Item = Vec2>) -> [[u8; MINIMAP_COLS]; MINIMAP_ROWS] {
    let mut density = [[0_u8; MINIMAP_COLS]; MINIMAP_ROWS];
    let map_w = crate::core::MAP_WIDTH;
    let map_h = crate::core::MAP_HEIGHT;
    for pos in positions {
        if !(0.0..=map_w).contains(&pos.x) || !(0.0..=map_h).contains(&pos.y) {
            continue;
        }
        let col = ((pos.x * (MINIMAP_COLS as f32 / map_w)) as usize).min(MINIMAP_COLS - 1);
        let row = ((pos.y * (MINIMAP_ROWS as f32 / map_h)) as usize).min(MINIMAP_ROWS - 1);
        density[row][col] = density[row][col].saturating_add(1);
    }
    density
}

fn minimap_band(count: u8) -> u8 {
    match count {
        0 => 0,
        1 => 1,
        2..=4 => 2,
        _ => 3,
    }
}

fn minimap_rect(size: Vec2) -> Rect {
    Rect::new(20.0, size.y - 142.0, 185.0, 124.0)
}

pub(super) fn director_rect(viewport: HudViewport) -> Rect {
    let mut rect = minimap_rect(viewport.size);
    rect.y -= viewport.sidebar_offset();
    rect
}

pub(crate) fn minimap_target(view_size: Vec2, mouse: Vec2) -> Option<Vec2> {
    target_in_rect(minimap_rect(view_size), mouse)
}

fn target_in_rect(map: Rect, mouse: Vec2) -> Option<Vec2> {
    contains_rect(map, mouse.x, mouse.y).then(|| vec2(
        (mouse.x - map.x) / map.w * crate::core::MAP_WIDTH,
        (mouse.y - map.y) / map.h * crate::core::MAP_HEIGHT,
    ))
}

#[derive(PartialEq)]
pub(super) enum MinimapControl {
    Camera,
    Waypoints,
}

/// Отрисовка тактической миникарты в левом нижнем углу с рамкой обзора, не выходящей за границы
pub(super) fn draw_minimap(
    world: &MatchView<'_>,
    cam_pos: Vec2,
    cam_zoom: f32,
    fonts: &GameFonts,
    interaction: &mut UiInteraction,
    viewport: HudViewport,
    control: MinimapControl,
) {
    let map = match control {
        MinimapControl::Camera => director_rect(viewport),
        MinimapControl::Waypoints => minimap_rect(viewport.size),
    };
    let Rect { x: mini_x, y: mini_y, w: mini_w, h: mini_h } = map;

    let map_w = crate::core::MAP_WIDTH;
    let map_h = crate::core::MAP_HEIGHT;

    // Проверка попадания курсора на миникарту
    if map.contains(Vec2::from(viewport.mouse())) {
        interaction.is_mouse_over_ui = true;
    }

    // Фон миникарты
    draw_rectangle(mini_x, mini_y, mini_w, mini_h, Color::new(0.05, 0.05, 0.08, 0.92));
    draw_rectangle_lines(mini_x, mini_y, mini_w, mini_h, 2.0, Color::new(0.6, 0.2, 0.2, 0.95));

    let to_mini = |p: Vec2| -> Vec2 {
        Vec2::new(
            mini_x + (p.x / map_w) * mini_w,
            mini_y + (p.y / map_h) * mini_h,
        )
    };

    // Двухпиксельные ячейки показывают плотность орды с ограниченным объёмом геометрии.
    let density = minimap_density(world.mobs.positions().iter().copied());
    let cell_w = mini_w / MINIMAP_COLS as f32;
    let cell_h = mini_h / MINIMAP_ROWS as f32;
    for (y, row) in density.iter().enumerate() {
        let mut x = 0;
        while x < row.len() {
            let band = minimap_band(row[x]);
            let start = x;
            x += 1;
            while x < row.len() && minimap_band(row[x]) == band {
                x += 1;
            }
            if band != 0 {
                let alpha = [0.0, 0.58, 0.78, 0.95][usize::from(band)];
                draw_rectangle(
                    mini_x + start as f32 * cell_w,
                    mini_y + y as f32 * cell_h,
                    (x - start) as f32 * cell_w,
                    cell_h,
                    Color::new(0.85, 0.25, 0.25, alpha),
                );
            }
        }
    }

    // Структуры (Алтари, Стены, Обелиски)
    for (pos, marker) in structure_markers(world.structures) {
        let sp = to_mini(pos);
        match marker {
            StructureMarker::Altar => {
                draw_circle(sp.x, sp.y, 3.5, PURPLE);
                draw_circle_lines(sp.x, sp.y, 3.5, 1.0, WHITE);
            }
            StructureMarker::Wall => {
                draw_rectangle(sp.x - 1.5, sp.y - 1.5, 3.0, 3.0, DARKGRAY);
                draw_rectangle_lines(sp.x - 1.5, sp.y - 1.5, 3.0, 3.0, 1.0, GRAY);
            }
            StructureMarker::ActiveObelisk => {
                let pulse = (get_time() as f32 * 8.0).sin().abs() * 3.0;
                draw_circle(sp.x, sp.y, 4.5 + pulse, Color::new(1.0, 0.2, 0.8, 0.9));
                draw_circle_lines(sp.x, sp.y, 6.5 + pulse, 1.5, GOLD);
            }
            StructureMarker::DormantObelisk => {
                draw_rectangle(sp.x - 2.5, sp.y - 2.5, 5.0, 5.0, Color::new(0.3, 0.2, 0.4, 0.8));
                draw_rectangle_lines(sp.x - 2.5, sp.y - 2.5, 5.0, 5.0, 1.0, PURPLE);
            }
        }
    }

    // Босс
    let bp = to_mini(world.bosses.boss_pos[0]);
    draw_circle(bp.x, bp.y, 4.5, YELLOW);
    draw_circle_lines(bp.x, bp.y, 4.5, 1.5, WHITE);

    // Рамка текущего обзора камеры (СТРОГО ОГРАНИЧЕНА ГРАНИЦАМИ МИНИКАРТЫ)
    let view_w = (viewport.size.x * viewport.scale / cam_zoom) * (mini_w / map_w);
    let view_h = (viewport.size.y * viewport.scale / cam_zoom) * (mini_h / map_h);
    let view_center = to_mini(cam_pos);

    let raw_vx1 = view_center.x - view_w / 2.0;
    let raw_vy1 = view_center.y - view_h / 2.0;
    let raw_vx2 = view_center.x + view_w / 2.0;
    let raw_vy2 = view_center.y + view_h / 2.0;

    let vx1 = raw_vx1.clamp(mini_x, mini_x + mini_w);
    let vy1 = raw_vy1.clamp(mini_y, mini_y + mini_h);
    let vx2 = raw_vx2.clamp(mini_x, mini_x + mini_w);
    let vy2 = raw_vy2.clamp(mini_y, mini_y + mini_h);

    let clamped_w = (vx2 - vx1).max(0.0);
    let clamped_h = (vy2 - vy1).max(0.0);

    // Радарная полупрозрачная подсветка зоны
    draw_rectangle(vx1, vy1, clamped_w, clamped_h, Color::new(1.0, 0.85, 0.2, 0.12));
    draw_rectangle_lines(vx1, vy1, clamped_w, clamped_h, 1.5, Color::new(1.0, 0.85, 0.3, 0.85));

    // Стилизованные тактические золотые уголки рамки камеры
    let corner_len = 7.0f32.min(clamped_w / 2.0).min(clamped_h / 2.0);
    if corner_len > 1.5 {
        // Верхний левый
        draw_line(vx1, vy1, vx1 + corner_len, vy1, 2.0, GOLD);
        draw_line(vx1, vy1, vx1, vy1 + corner_len, 2.0, GOLD);
        // Верхний правый
        draw_line(vx2, vy1, vx2 - corner_len, vy1, 2.0, GOLD);
        draw_line(vx2, vy1, vx2 - corner_len, vy1 + corner_len, 2.0, GOLD);
        // Нижний левый
        draw_line(vx1, vy2, vx1 + corner_len, vy2, 2.0, GOLD);
        draw_line(vx1, vy2, vx1, vy2 - corner_len, 2.0, GOLD);
        // Нижний правый
        draw_line(vx2, vy2, vx2 - corner_len, vy2, 2.0, GOLD);
        draw_line(vx2, vy2, vx2, vy2 - corner_len, 2.0, GOLD);
    }

    // Центральное перекрестье камеры
    if clamped_w > 12.0 && clamped_h > 12.0 {
        let cx = (vx1 + vx2) / 2.0;
        let cy = (vy1 + vy2) / 2.0;
        draw_line(cx - 3.5, cy, cx + 3.5, cy, 1.0, Color::new(1.0, 1.0, 1.0, 0.65));
        draw_line(cx, cy - 3.5, cx, cy + 3.5, 1.0, Color::new(1.0, 1.0, 1.0, 0.65));
    }

    // Подпись
    let label = match control {
        MinimapControl::Camera => "КАРТА: ТЯНИТЕ ЛКМ",
        MinimapControl::Waypoints => "КАРТА АРЕНЫ (ПКМ)",
    };
    fonts.draw_text(label, mini_x + 6.0, mini_y + 14.0, 11.0, LIGHTGRAY);
}
