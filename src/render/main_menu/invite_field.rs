//! Local editor for the opaque invitation shown in the network menu.
use macroquad::prelude::*;
use std::ops::Range;

use crate::render::font::GameFonts;

const MAX_INVITE_BYTES: usize = 8_192;
const INSET_Y: f32 = 2.0;
const INSET: f32 = 10.0;

fn field_metrics(height: f32) -> (u16, f32, f32) {
    let font = (height * 0.60).clamp(9.0, 16.0).floor() as u16;
    let cell = f32::from(font) * 0.875;
    let baseline = height * 0.50 + f32::from(font) * 0.32;
    (font, cell, baseline)
}

#[derive(Default)]
pub(super) struct InviteField {
    value: String,
    caret: usize,
    anchor: usize,
    first: usize,
}

impl InviteField {
    pub(super) fn text(&self) -> &str {
        &self.value
    }

    fn selection(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    fn move_to(&mut self, where_: usize, extend: bool) {
        debug_assert!(self.value.is_char_boundary(where_));
        self.caret = where_;
        if !extend {
            self.anchor = where_;
        }
    }

    fn forward(&self, byte: usize, cells: usize) -> usize {
        self.value[byte..].char_indices().nth(cells)
            .map_or(self.value.len(), |(offset, _)| byte + offset)
    }

    fn backward(&self, byte: usize, cells: usize) -> usize {
        if cells == 0 {
            return byte;
        }
        self.value[..byte].char_indices().rev().nth(cells - 1)
            .map_or(0, |(offset, _)| offset)
    }

    fn move_one(&mut self, right: bool, extend: bool) {
        let selection = self.selection();
        let where_ = match (right, extend || selection.is_empty()) {
            (true, true) => self.forward(self.caret, 1),
            (false, true) => self.backward(self.caret, 1),
            (true, false) => selection.end,
            (false, false) => selection.start,
        };
        self.move_to(where_, extend);
    }

    fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.value.len();
    }

    fn replace(&mut self, range: Range<usize>, text: &str) -> bool {
        if self.value.len() - range.len() + text.len() > MAX_INVITE_BYTES {
            return false;
        }
        let caret = range.start + text.len();
        self.first = self.first.min(range.start);
        self.value.replace_range(range, text);
        self.move_to(caret, false);
        true
    }

    fn paste(&mut self, text: &str, replace_all: bool) {
        let text = text.trim();
        if text.len() > MAX_INVITE_BYTES || text.chars().any(char::is_control) {
            return;
        }
        let selection = self.selection();
        let range = if replace_all || selection.is_empty() {
            // Keep the old paste shortcut: with no selection a new invitation
            // replaces the previous one instead of corrupting it by appending.
            0..self.value.len()
        } else {
            selection
        };
        self.replace(range, text);
    }

    fn type_char(&mut self, ch: char) {
        if ch.is_ascii_graphic() {
            self.replace(self.selection(), ch.encode_utf8(&mut [0; 4]));
        }
    }

    fn erase(&mut self, backward: bool) {
        let mut range = self.selection();
        if range.is_empty() {
            if backward {
                range.start = self.backward(self.caret, 1);
            } else {
                range.end = self.forward(self.caret, 1);
            }
        }
        if !range.is_empty() {
            self.replace(range, "");
        }
    }

    fn visible(&mut self, cells: usize) -> Range<usize> {
        // Keep the current scroll origin unless the caret would leave the field
        // or the window can expose more of the text after a resize/deletion.
        self.first = self.first.min(self.caret).min(self.backward(self.value.len(), cells));
        if self.caret > self.forward(self.first, cells) {
            self.first = self.backward(self.caret, cells);
        }
        self.first..self.forward(self.first, cells)
    }

    fn read_clipboard(&mut self, replace_all: bool) {
        if let Some(text) = macroquad::window::miniquad::window::clipboard_get() {
            self.paste(&text, replace_all);
        }
    }

    fn read_keys(&mut self) {
        let down = |key| is_key_down(key) || is_key_pressed(key);
        let control = (down(KeyCode::LeftControl) || down(KeyCode::RightControl))
            && !down(KeyCode::RightAlt);
        let shift = down(KeyCode::LeftShift) || down(KeyCode::RightShift);
        if control && is_key_pressed(KeyCode::A) {
            self.select_all();
        } else if control && is_key_pressed(KeyCode::V) {
            self.read_clipboard(false);
        } else if control && is_key_pressed(KeyCode::C) {
            let selection = self.selection();
            if !selection.is_empty() {
                macroquad::window::miniquad::window::clipboard_set(&self.value[selection]);
            }
        } else if is_key_pressed(KeyCode::Backspace) {
            self.erase(true);
        } else if is_key_pressed(KeyCode::Delete) {
            self.erase(false);
        } else if is_key_pressed(KeyCode::Home) {
            self.move_to(0, shift);
        } else if is_key_pressed(KeyCode::End) {
            self.move_to(self.value.len(), shift);
        } else if is_key_pressed(KeyCode::Left) {
            self.move_one(false, shift);
        } else if is_key_pressed(KeyCode::Right) {
            self.move_one(true, shift);
        }
        // The character event may accompany the key event. In particular,
        // Ctrl+A/C/V must never type a printable character into the field.
        while let Some(ch) = get_char_pressed() {
            if !control {
                self.type_char(ch);
            }
        }
    }

    pub(super) fn draw(
        &mut self,
        rect: Rect,
        active: bool,
        paste_clicked: bool,
        fonts: &GameFonts,
    ) -> bool {
        let (mx, my) = mouse_position();
        let hover = rect.contains(vec2(mx, my));
        let left = rect.x + INSET;
        let width = (rect.w - 2.0 * INSET).max(0.0);
        let (font_size, cell_width, baseline) = field_metrics(rect.h);
        let cells = ((width - 2.0) / cell_width).floor().max(0.0) as usize;

        let mut active = active;
        if paste_clicked {
            active = true;
            self.read_clipboard(true);
        } else if is_mouse_button_pressed(MouseButton::Left) {
            active = hover;
            if active {
                let view = self.visible(cells);
                let index = ((mx - left) / cell_width).round().clamp(0.0, cells as f32) as usize;
                self.move_to(self.forward(view.start, index), false);
            }
        }
        if active {
            self.read_keys();
            active = !is_key_pressed(KeyCode::Enter);
        }
        if !active {
            self.anchor = self.caret;
        }

        draw_rectangle(rect.x, rect.y, rect.w, rect.h, Color::new(0.025, 0.03, 0.055, 1.0));
        draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.2, if active || hover { GOLD } else { GRAY });
        fonts.draw_heading("ПРИГЛАШЕНИЕ В КОМНАТУ", left, rect.y - 5.0, 11.0, LIGHTGRAY);
        if cells == 0 || rect.h <= 2.0 * INSET_Y {
            return active;
        }

        let view = self.visible(cells);
        let column = |byte: usize| self.value[view.start..byte.clamp(view.start, view.end)].chars().count() as f32;
        let x_at = |byte| left + column(byte) * cell_width;
        let dpi = screen_dpi_scale();
        let x1 = (left * dpi).ceil() as i32;
        let y1 = ((rect.y + INSET_Y) * dpi).ceil() as i32;
        let x2 = ((left + width) * dpi).floor() as i32;
        let y2 = ((rect.y + rect.h - INSET_Y) * dpi).floor() as i32;
        // This is the default-camera menu on the window thread. Do not hold
        // the internal GL borrow across Macroquad draw calls.
        unsafe { get_internal_gl().quad_gl.scissor(Some((x1, y1, x2 - x1, y2 - y1))) };
        if active {
            let selection = self.selection();
            let selected_x = x_at(selection.start);
            let selected_w = x_at(selection.end) - selected_x;
            if selected_w > 0.0 {
                draw_rectangle(selected_x, rect.y + INSET_Y, selected_w, rect.h - 2.0 * INSET_Y, Color::new(0.23, 0.34, 0.55, 1.0));
            }
        }

        if self.value.is_empty() && !active {
            fonts.draw_text("Вставьте код приглашения", left, rect.y + baseline, (f32::from(font_size) - 2.0).max(9.0), GRAY);
        } else {
            let font = fonts.text_font.as_ref().or(fonts.heading_font.as_ref());
            for (cell, ch) in self.value[view.clone()].chars().enumerate() {
                let mut utf8 = [0; 4];
                let glyph: &str = ch.encode_utf8(&mut utf8);
                let glyph_w = measure_text(glyph, font, font_size, 1.0).width;
                let aspect = (cell_width / glyph_w.max(cell_width)).min(1.0);
                let x = left + cell as f32 * cell_width + (cell_width - glyph_w * aspect) * 0.5;
                draw_text_ex(glyph, x, rect.y + baseline, TextParams {
                    font, font_size, font_scale_aspect: aspect, color: WHITE, ..Default::default()
                });
            }
        }
        if active && (get_time() % 1.0 < 0.6) {
            draw_rectangle(x_at(self.caret), rect.y + INSET_Y + 1.0, 1.5, rect.h - 2.0 * INSET_Y - 2.0, GOLD);
        }
        unsafe { get_internal_gl().quad_gl.scissor(None) };
        active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_caret_fit_high_dpi_row_heights() {
        for height in [15.0, 20.8, 43.0] {
            let (font, cell, baseline) = field_metrics(height);
            assert!(baseline - f32::from(font) * 0.7 >= INSET_Y);
            assert!(baseline + f32::from(font) * 0.2 <= height - INSET_Y);
            assert!(cell > 0.0 && height - 2.0 * INSET_Y - 2.0 > 0.0);
        }
    }

    #[test]
    fn long_invite_keeps_caret_visible_without_truncating_value() {
        let mut input = InviteField::default();
        let long = format!("iroh://{}", "x".repeat(MAX_INVITE_BYTES - 7));
        input.paste(&long, true);
        assert_eq!(input.visible(10), MAX_INVITE_BYTES - 10..MAX_INVITE_BYTES);
        assert_eq!(input.text(), long);
        input.move_to(0, false);
        assert_eq!(input.visible(10), 0..10);
        input.move_to(6, false);
        assert_eq!(input.visible(4), 2..6);
        assert_eq!(input.visible(0), 6..6);
    }

    #[test]
    fn select_all_replaces_by_paste_type_or_delete_even_at_byte_limit() {
        let mut input = InviteField::default();
        input.paste(&"a".repeat(MAX_INVITE_BYTES), true);
        input.select_all();
        input.type_char('x');
        assert_eq!(input.text(), "x");
        input.select_all();
        input.paste("  iroh://new  ", false);
        assert_eq!(input.text(), "iroh://new");
        input.select_all();
        input.erase(false);
        assert!(input.text().is_empty());
    }

    #[test]
    fn preserves_old_paste_validation_and_full_replacement_without_selection() {
        let mut input = InviteField::default();
        input.paste("iroh://old", true);
        input.paste(" z\nx ", false);
        input.paste(&"a".repeat(MAX_INVITE_BYTES + 1), true);
        assert_eq!(input.text(), "iroh://old");
        input.paste("\r\n iroh://new \r\n", false);
        assert_eq!(input.text(), "iroh://new");
    }

    #[test]
    fn pasted_non_ascii_and_selection_keep_utf8_boundaries() {
        let mut input = InviteField::default();
        input.paste("aяб🌱z", true);
        let view = input.visible(2);
        assert_eq!(&input.text()[view], "🌱z");
        input.move_one(false, false);
        input.move_one(false, true);
        assert_eq!(&input.value[input.selection()], "🌱");
        input.paste("Q", false);
        assert_eq!(input.text(), "aябQz");
        input.move_one(false, false);
        input.erase(true);
        assert_eq!(input.text(), "aяQz");
    }
}
