use macroquad::prelude::{Rect, Vec2};

pub(super) struct BossLayout {
    pub panel: Rect,
    pub controls: [Rect; 3],
    pub compact: bool,
    pub hp_bar: Rect,
    pub xp_bar: Rect,
    pub stats_y: f32,
    pub dash_x: f32,
    pub dash_y: f32,
    pub pending_x: f32,
    pub weapon_y: f32,
    pub weapon_size: f32,
    pub passive_x: f32,
    pub passive_y: f32,
    pub passive_size: f32,
}

impl BossLayout {
    pub fn blocks_pointer(&self, mouse: Vec2) -> bool {
        self.panel.contains(mouse) || self.controls.iter().any(|button| button.contains(mouse))
    }

    pub fn new(w: f32) -> Self {
        let side_controls = w >= 880.0;
        let width = (w - 16.0).clamp(1.0, 680.0);
        let x = if side_controls {
            ((w - width) / 2.0).min(w - 188.0 - width)
        } else {
            (w - width) / 2.0
        };
        let y = 12.0;
        let compact = width < 670.0;
        let stacked = width < 554.0;
        let bar_left = if compact { 12.0 } else { 245.0 };
        let bar_w = if compact {
            ((width - 36.0) / 2.0).max(1.0)
        } else {
            200.0
        };
        let bar_y = y + if compact { 24.0 } else { 6.0 };
        let hp_bar = Rect::new(x + bar_left, bar_y, bar_w, 13.0);
        let xp_bar = Rect::new(hp_bar.right() + if compact { 12.0 } else { 15.0 }, bar_y, bar_w, 13.0);
        let stats_y = y + if compact { 53.0 } else { 35.0 };
        let dash_y = stats_y + if stacked { 16.0 } else { 0.0 };
        let dash_x = x + if stacked { 12.0 } else { 245.0 };
        let pending_x = x + if stacked { width - 115.0 } else { 460.0 };
        let weapon_y = dash_y + 9.0;
        let weapon_size = if stacked {
            ((width - 90.0) / 6.0).clamp(12.0, 32.0)
        } else if compact {
            34.0
        } else {
            40.0
        };
        let passive_size = if compact { 24.0 } else { 28.0 };
        let passive_x = if stacked {
            x + 12.0
        } else {
            x + 76.0 + 6.0 * (weapon_size + 4.0)
        };
        let passive_y = if stacked {
            weapon_y + weapon_size + 4.0
        } else {
            weapon_y + (weapon_size - passive_size) / 2.0
        };
        let panel = Rect::new(x, y, width, (passive_y + passive_size + 8.0 - y).max(108.0));
        let controls = if side_controls {
            [
                Rect::new(w - 180.0, 12.0, 165.0, 28.0),
                Rect::new(w - 180.0, 44.0, 165.0, 24.0),
                Rect::new(w - 180.0, 72.0, 165.0, 24.0),
            ]
        } else {
            let button_w = ((width - 8.0) / 3.0).clamp(1.0, 165.0);
            std::array::from_fn(|i| {
                Rect::new(
                    panel.right() - 3.0 * button_w - 8.0 + i as f32 * (button_w + 4.0),
                    panel.bottom() + 4.0,
                    button_w,
                    24.0,
                )
            })
        };
        Self {
            panel,
            controls,
            compact,
            hp_bar,
            xp_bar,
            stats_y,
            dash_x,
            dash_y,
            pending_x,
            weapon_y,
            weapon_size,
            passive_x,
            passive_y,
            passive_size,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_controls_and_inventory_fit_after_resize() {
        for width in [320., 480., 640., 800., 880., 1024., 1280.] {
            let l = BossLayout::new(width);
            for button in l.controls {
                assert!(button.x >= 0. && button.right() <= width);
                assert!(!button.overlaps(&l.panel));
            }
            assert!(l.xp_bar.right() <= l.panel.right());
            assert!(l.passive_x + 58.0 + 6.0 * (l.passive_size + 4.0) - 4.0 <= l.panel.right());
        }
    }
}
