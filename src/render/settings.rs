use macroquad::prelude::*;

use crate::audio::{AudioEvent, AudioManager};
use crate::render::{font::GameFonts, main_menu::MainMenu};

const INK: Color = Color::from_hex(0x0d1320);
const SURFACE: Color = Color::from_hex(0x172334);
const BORDER: Color = Color::from_hex(0x455368);
const ACCENT: Color = Color::from_hex(0xf4ce81);

pub(super) fn root_panel(limit: f32) -> Rect {
    layout_panel(screen_width(), screen_height(), limit)
}

fn layout_panel(width: f32, height: f32, limit: f32) -> Rect {
    let w = (width - 28.0).clamp(1.0, limit);
    let h = (height - 28.0).clamp(1.0, 666.0);
    Rect::new((width - w) * 0.5, (height - h) * 0.5, w, h)
}

pub(super) fn content(panel: Rect) -> Rect {
    Rect::new(panel.x + 12.0, panel.y + 66.0, (panel.w - 24.0).max(1.0), (panel.h - 78.0).max(1.0))
}

pub(super) fn two_columns(panel: Rect) -> Option<(Rect, Rect)> {
    let r = content(panel);
    (r.w >= 760.0).then(|| {
        let left = r.w * 0.31;
        (Rect::new(r.x, r.y, left, r.h), Rect::new(r.x + left + 14.0, r.y, r.w - left - 14.0, r.h))
    })
}

pub(super) fn pair(rect: Rect) -> [Rect; 2] {
    let width = ((rect.w - 8.0) * 0.5).max(1.0);
    [Rect::new(rect.x, rect.y, width, rect.h), Rect::new(rect.x + width + 8.0, rect.y, width, rect.h)]
}

pub(super) fn stepper(rect: Rect) -> [Rect; 3] {
    let edge = 44.0f32.min(rect.w * 0.22);
    [
        Rect::new(rect.x, rect.y, edge, rect.h),
        Rect::new(rect.x + edge + 8.0, rect.y, (rect.w - 2.0 * edge - 16.0).max(1.0), rect.h),
        Rect::new(rect.right() - edge, rect.y, edge, rect.h),
    ]
}

pub(super) struct Rows {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rows {
    pub(super) fn new(area: Rect) -> Self {
        Self::with_count(area, 9.0)
    }

    pub(super) fn with_count(area: Rect, count: f32) -> Self {
        Self { x: area.x + 12.0, y: area.y + 12.0, w: (area.w - 24.0).max(1.0),
            h: ((area.h - 24.0) / count).clamp(16.0, 53.0) }
    }

    pub(super) fn next(&mut self) -> Rect {
        let rect = Rect::new(self.x, self.y, self.w, self.h - 5.0);
        self.y += self.h;
        rect
    }
}

pub(super) fn hover(rect: Rect) -> bool {
    let (x, y) = mouse_position();
    rect.contains(vec2(x, y))
}

pub(super) fn clicked(rect: Rect) -> bool {
    hover(rect) && is_mouse_button_pressed(MouseButton::Left)
}

pub(super) fn card(rect: Rect) {
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, INK);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.0, BORDER);
}

pub(super) fn title(fonts: &GameFonts, panel: Rect, name: &str) {
    label_at(fonts, Rect::new(panel.x + 14.0, panel.y + 6.0, panel.w - 28.0, 51.0),
        name, 32.0, ACCENT, true, false);
}

pub(super) fn heading(fonts: &GameFonts, rect: Rect, label: &str) {
    label_at(fonts, rect, label, (rect.h * 0.66).clamp(13.0, 26.0), ACCENT, true, false);
}

pub(super) fn label(fonts: &GameFonts, rect: Rect, label: &str, color: Color) {
    label_at(fonts, rect, label, (rect.h * 0.67).clamp(12.0, 18.0), color, false, false);
}

fn label_at(fonts: &GameFonts, rect: Rect, label: &str, size: f32, color: Color, bold: bool, center: bool) {
    let width = (rect.w - 12.0).max(1.0);
    let measure = |text: &str| if bold {
        fonts.measure_heading(text, size).width
    } else {
        fonts.measure_text(text, size).width
    };
    let truncated;
    let render = if measure(label) <= width {
        label
    } else {
        truncated = elide(label, width, measure);
        &truncated
    };
    let x = if center { rect.x + (rect.w - measure(render)) * 0.5 } else { rect.x + 6.0 };
    let y = rect.center().y + size * 0.33;
    if bold {
        fonts.draw_heading(render, x, y, size, color);
    } else {
        fonts.draw_text(render, x, y, size, color);
    }
}

fn elide(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> String {
    if measure("…") > width {
        return String::new();
    }
    let mut visible = text.to_owned();
    loop {
        visible.pop();
        visible.push('…');
        if measure(&visible) <= width {
            return visible;
        }
        visible.pop();
    }
}

pub(super) fn button(fonts: &GameFonts, rect: Rect, label: &str, primary: bool) -> bool {
    let hover = hover(rect);
    let fill = if hover { Color::from_hex(0x303b49) }
        else if primary { Color::from_hex(0x273140) } else { SURFACE };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.2, if hover || primary { ACCENT } else { BORDER });
    label_at(fonts, rect, label, (rect.h * 0.64).clamp(12.0, 22.0), if primary { ACCENT } else { WHITE }, true, true);
    hover && is_mouse_button_pressed(MouseButton::Left)
}

pub(super) fn field(fonts: &GameFonts, rect: Rect, value: &str, active: bool) {
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, Color::from_hex(0x090d17));
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.2, if active || hover(rect) { ACCENT } else { BORDER });
    if active {
        let value = format!("{value}│");
        label_at(fonts, rect, &value, (rect.h * 0.67).clamp(12.0, 18.0), WHITE, false, false);
    } else {
        label(fonts, rect, value, WHITE);
    }
}

/// A paused frame may paint the arena, but it must not poll the live HUD.
pub(crate) fn live_hud<T: Default>(paused: bool, render: impl FnOnce() -> T) -> T {
    if paused { T::default() } else { render() }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    None,
    Resume,
    Restart,
    OpenCodex,
    MainMenu,
}

#[derive(Default)]
pub(crate) struct PauseMenu {
    viewing_settings: bool,
    confirming_exit: bool,
    copied_until: f64,
}

pub(crate) struct PauseStatus<'a> {
    pub(crate) networked: bool,
    pub(crate) guest: bool,
    pub(crate) confirmed: bool,
    pub(crate) description: &'a str,
    pub(crate) invitation: Option<&'a str>,
}

impl PauseMenu {
    pub(crate) fn open_settings(&mut self, menu: &mut MainMenu) {
        self.viewing_settings = true;
        menu.reset_preferences_view();
    }

    /// Escape is handled inside the open overlay, not by another pause toggle.
    pub(crate) fn captures_escape(&self) -> bool {
        self.viewing_settings || self.confirming_exit
    }

    pub(crate) fn draw(
        &mut self, fonts: &GameFonts, audio: &mut AudioManager, menu: &mut MainMenu,
        status: PauseStatus<'_>,
    ) -> SettingsAction {
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.76));
        let panel = root_panel(930.0);
        card(panel);
        let title_text = match (status.networked, status.confirmed) {
            (true, true) => "Сетевая пауза",
            (true, false) => "Меню матча",
            (false, _) => "Пауза",
        };
        title(fonts, panel, title_text);
        if self.viewing_settings {
            let prefs = content(panel);
            card(prefs);
            if menu.draw_preferences(fonts, prefs, audio) {
                self.viewing_settings = false;
            }
            return SettingsAction::None;
        }
        let columns = two_columns(panel);
        let area = content(panel);
        let (nav, detail) = columns.unwrap_or((area, area));
        let mut row = Rows::new(nav);
        if self.confirming_exit {
            heading(fonts, row.next(), "Покинуть матч?");
            let consequence = if status.networked && !status.guest {
                "Комната закроется для друзей."
            } else if status.guest {
                "Вы отключитесь от комнаты."
            } else {
                "Текущий матч завершится."
            };
            label(fonts, row.next(), consequence, LIGHTGRAY);
            if button(fonts, row.next(), "Остаться в матче", true) || is_key_pressed(KeyCode::Escape) {
                self.confirming_exit = false;
                return SettingsAction::None;
            }
            if button(fonts, row.next(), "Покинуть матч", false) {
                self.confirming_exit = false;
                audio.handle_event(AudioEvent::UiClick);
                return SettingsAction::MainMenu;
            }
            return SettingsAction::None;
        }
        if button(fonts, row.next(), "Продолжить", true) {
            audio.handle_event(AudioEvent::UiClick);
            return SettingsAction::Resume;
        }
        if button(fonts, row.next(), "Настройки", false) {
            self.open_settings(menu);
            audio.handle_event(AudioEvent::UiClick);
            return SettingsAction::None;
        }
        if button(fonts, row.next(), "Открыть кодекс", false) {
            audio.handle_event(AudioEvent::UiClick);
            return SettingsAction::OpenCodex;
        }
        if !status.guest && button(fonts, row.next(), "Начать заново", false) {
            audio.handle_event(AudioEvent::UiClick);
            return SettingsAction::Restart;
        }
        if button(fonts, row.next(), "Покинуть матч", false) {
            self.confirming_exit = true;
            audio.handle_event(AudioEvent::UiClick);
        }
        if columns.is_some() {
            card(detail);
            row = Rows::new(detail);
        }
        if status.networked {
            label(fonts, row.next(), status.description, LIGHTGRAY);
            if let Some(code) = status.invitation {
                let label = if get_time() < self.copied_until { "Приглашение скопировано" } else { "Скопировать приглашение" };
                if button(fonts, row.next(), label, false) {
                    macroquad::miniquad::window::clipboard_set(code);
                    self.copied_until = get_time() + 3.0;
                    audio.handle_event(AudioEvent::UiClick);
                }
            }
        }
        SettingsAction::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paused_hud_cannot_read_input_or_emit_a_draft_choice() {
        let mut read = 0;
        let selection = live_hud(true, || { read += 1; Some(2) });
        assert_eq!((selection, read), (None, 0));
        let selection = live_hud(false, || { read += 1; Some(2) });
        assert_eq!((selection, read), (Some(2), 1));
    }
    #[test]
    fn wide_and_narrow_geometry_keep_hit_targets_inside_panel() {
        let wide = layout_panel(1280.0, 720.0, 990.0);
        let (left, right) = two_columns(wide).unwrap();
        assert!(left.right() < right.x);
        for (w, h) in [(1280.0, 720.0), (700.0, 720.0), (650.0, 480.0)] {
            let panel = layout_panel(w, h, 990.0);
            let mut area = content(panel);
            if two_columns(panel).is_none() {
                area.y += 49.0;
                area.h -= 49.0;
            }
            let mut rows = Rows::new(area);
            for _ in 0..9 {
                let rect = rows.next();
                assert!(rect.x >= 0.0 && rect.y >= 0.0);
                assert!(rect.right() <= w && rect.bottom() < h);
            }
        }
    }

    #[test]
    fn truncates_at_a_character_boundary() {
        let measure = |text: &str| text.chars().count() as f32;
        assert_eq!(elide("длинное имя", 5.0, measure), "длин…");
        assert!(elide("имя", 0.0, measure).is_empty());
    }
}
