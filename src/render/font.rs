use std::borrow::Cow;
use macroquad::prelude::*;

pub const BASE_FONT_SIZE: f32 = 32.0;

/// Квантование размеров шрифта для предотвращения мыла и блюра (downsampling blur).
/// Для размеров <= 18px глифы растрируются в атлас строго в натуральном масштабе 1:1.
/// Для крупных заголовков используются фиксированные базовые тиры (20, 24, 32).
pub fn quantize_font_size(size: f32) -> (u16, f32) {
    let s = size.round() as u16;
    if s <= 18 {
        // Честный 1:1 пиксельный рендеринг без билинейного размытия текстуры
        (s.max(9), 1.0)
    } else if s <= 22 {
        (20, size / 20.0)
    } else if s <= 28 {
        (24, size / 24.0)
    } else {
        (32, size / 32.0)
    }
}

// Some UI symbols are absent from the bundled Cyrillic font.
fn replacement(c: char) -> Option<&'static str> {
    Some(match c {
        '➔' | '→' | '↳' => "->",
        '▶' => ">",
        '◀' => "<",
        '▲' | '▴' => "^",
        '▼' | '▾' => "v",
        '⏸' => "||",
        '⟲' | '🔄' => "↺",
        '⚙' | '👑' => "[*]",
        '⚡' => "!",
        '⭐' | '🔥' | '✨' | '🔮' | '💡' => "*",
        '⚔' => "X",
        '🛡' => "[#]",
        '📈' => "+",
        '📖' | '📜' => "[i]",
        '⏱' => "T:",
        '🔊' | '🔈' | '🔉' => "))",
        '🔇' => "[X]",
        '🎵' | '🎶' | '🔀' => "~",
        '⚠' => "[!]",
        '🔒' => "[L]",
        '\u{fe0f}' | '🎮' | '🚪' | '🏛' | '🧱' => "",
        c if c as u32 >= 0x1F000 => "",
        _ => return None,
    })
}

const CLEAN_CACHE_LIMIT: usize = 96;

#[derive(Default)]
struct CleanText {
    labels: std::collections::HashMap<Box<str>, String>,
}

impl CleanText {
    fn get<'a>(&'a mut self, text: &'a str) -> Cow<'a, str> {
        let Some(start) = text.find(|c| c >= '\u{2000}' && replacement(c).is_some()) else {
            return Cow::Borrowed(text);
        };
        let clean = || {
            let mut out = String::with_capacity(text.len());
            out.push_str(&text[..start]);
            for c in text[start..].chars() {
                if let Some(symbol) = replacement(c) {
                    out.push_str(symbol);
                } else {
                    out.push(c);
                }
            }
            out
        };
        if text.len() > 512 {
            return Cow::Owned(clean());
        }
        if !self.labels.contains_key(text) {
            if self.labels.len() == CLEAN_CACHE_LIMIT {
                self.labels.clear();
            }
            self.labels.insert(text.into(), clean());
        }
        Cow::Borrowed(&self.labels[text])
    }
}

pub struct GameFonts {
    cleaned: std::cell::RefCell<CleanText>,
    pub heading_font: Option<Font>,
    pub text_font: Option<Font>,
}

impl GameFonts {
    pub fn load() -> Self {
        // Приоритетная загрузка согласованной пары шрифтов (Bold для заголовков, Regular для текста)
        let heading_paths = [
            "assets/fonts/GameFont-Bold.ttf",
            "assets/fonts/Rubik-Bold.ttf",
            "C:/Windows/Fonts/segoeuib.ttf",
            "C:/Windows/Fonts/bahnschrift.ttf",
            "C:/Windows/Fonts/arialbd.ttf",
            "assets/fonts/RussoOne-Regular.ttf",
        ];

        let text_paths = [
            "assets/fonts/GameFont-Regular.ttf",
            "assets/fonts/Rubik-Regular.ttf",
            "assets/fonts/Rubik.ttf",
            "C:/Windows/Fonts/segoeui.ttf",
            "C:/Windows/Fonts/calibri.ttf",
            "C:/Windows/Fonts/arial.ttf",
            "assets/fonts/RussoOne-Regular.ttf",
        ];

        let mut heading_font = None;
        let mut text_font = None;

        for path in heading_paths {
            if let Ok(bytes) = std::fs::read(path) {
                if let Ok(mut font) = load_ttf_font_from_bytes(&bytes) {
                    font.set_filter(miniquad::FilterMode::Linear);
                    heading_font = Some(font);
                    break;
                }
            }
        }

        for path in text_paths {
            if let Ok(bytes) = std::fs::read(path) {
                if let Ok(mut font) = load_ttf_font_from_bytes(&bytes) {
                    font.set_filter(miniquad::FilterMode::Linear);
                    text_font = Some(font);
                    break;
                }
            }
        }

        // Если один не загрузился, используем второй
        if heading_font.is_none() {
            heading_font = text_font.clone();
        }
        if text_font.is_none() {
            text_font = heading_font.clone();
        }

        // Предварительный прогрев кэша атласа для ключевых используемых размеров
        let mut warmup_chars: Vec<char> = Font::latin_character_list();
        let cyrillic_and_symbols = "абвгдеёжзийклмнопрстуфхцчшщъыьэюяАБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ 0123456789%:-+.,!?/\\()[]{}<>_=#*~|^$\"'`№@&•—–«»…";
        for c in cyrillic_and_symbols.chars() {
            warmup_chars.push(c);
        }

        // Прогреваем text_font на часто используемых размерах UI и описаний
        let text_sizes = [9u16, 10, 11, 12, 13, 14, 16, 18];
        if let Some(ref font) = text_font {
            for &s in &text_sizes {
                font.populate_font_cache(&warmup_chars, s);
            }
        }

        // Прогреваем heading_font на стандартных размерах заголовков
        let heading_sizes = [11u16, 12, 13, 14, 16, 18, 20, 24, 32];
        if let Some(ref font) = heading_font {
            for &s in &heading_sizes {
                font.populate_font_cache(&warmup_chars, s);
            }
        }

        Self {
            cleaned: Default::default(),
            heading_font,
            text_font,
        }
    }

    pub fn draw_text(&self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        let mut cleaned = self.cleaned.borrow_mut();
        let clean = cleaned.get(text);
        let font_ref = self.text_font.as_ref().or(self.heading_font.as_ref());
        if let Some(font) = font_ref {
            let (raster_size, scale) = quantize_font_size(size);
            draw_text_ex(
                &clean,
                x,
                y,
                TextParams {
                    font: Some(font),
                    font_size: raster_size,
                    font_scale: scale,
                    font_scale_aspect: 1.0,
                    color,
                    ..Default::default()
                },
            );
        } else {
            draw_text(&clean, x, y, size, color);
        }
    }

    pub fn draw_heading(&self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        let mut cleaned = self.cleaned.borrow_mut();
        let clean = cleaned.get(text);
        let font_ref = self.heading_font.as_ref().or(self.text_font.as_ref());
        if let Some(font) = font_ref {
            let (raster_size, scale) = quantize_font_size(size);
            draw_text_ex(
                &clean,
                x,
                y,
                TextParams {
                    font: Some(font),
                    font_size: raster_size,
                    font_scale: scale,
                    font_scale_aspect: 1.0,
                    color,
                    ..Default::default()
                },
            );
        } else {
            draw_text(&clean, x, y, size, color);
        }
    }

    pub fn measure_text(&self, text: &str, size: f32) -> TextDimensions {
        let mut cleaned = self.cleaned.borrow_mut();
        let clean = cleaned.get(text);
        self.measure_clean_text(&clean, size)
    }

    fn measure_clean_text(&self, clean: &str, size: f32) -> TextDimensions {
        let font_ref = self.text_font.as_ref().or(self.heading_font.as_ref());
        if let Some(font) = font_ref {
            let (raster_size, scale) = quantize_font_size(size);
            measure_text(clean, Some(font), raster_size, scale)
        } else {
            measure_text(&clean, None, size.round() as u16, 1.0)
        }
    }

    pub fn measure_heading(&self, text: &str, size: f32) -> TextDimensions {
        let mut cleaned = self.cleaned.borrow_mut();
        let clean = cleaned.get(text);
        let font_ref = self.heading_font.as_ref().or(self.text_font.as_ref());
        if let Some(font) = font_ref {
            let (raster_size, scale) = quantize_font_size(size);
            measure_text(&clean, Some(font), raster_size, scale)
        } else {
            measure_text(&clean, None, size.round() as u16, 1.0)
        }
    }

    /// Разбивает текст на строки так, чтобы ни одна строка не превышала max_width
    pub fn wrap_text(&self, text: &str, size: f32, max_width: f32) -> Vec<String> {
        let mut cleaned = self.cleaned.borrow_mut();
        let clean = cleaned.get(text);
        let mut lines = Vec::new();
        for paragraph in clean.split('\n') {
            let mut current_line = String::new();
            for word in paragraph.split_whitespace() {
                let end = current_line.len();
                if end != 0 {
                    current_line.push(' ');
                }
                current_line.push_str(word);
                if self.measure_clean_text(&current_line, size).width > max_width {
                    if end == 0 {
                        lines.push(std::mem::take(&mut current_line));
                    } else {
                        current_line.truncate(end);
                        lines.push(std::mem::take(&mut current_line));
                        current_line.push_str(word);
                    }
                }
            }
            if !current_line.is_empty() {
                lines.push(current_line);
            }
        }
        lines
    }

    /// Отрисовывает текст с автоматическим переносом по словам и возвращает конечную y-координату
    pub fn draw_text_wrapped(
        &self,
        text: &str,
        x: f32,
        mut y: f32,
        size: f32,
        line_spacing: f32,
        max_width: f32,
        color: Color,
    ) -> f32 {
        let lines = self.wrap_text(text, size, max_width);
        for line in &lines {
            self.draw_text(line, x, y, size, color);
            y += line_spacing;
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_font_assets_valid_ttf() {
        // Проверяем, что в assets/fonts нет поврежденных HTML файлов
        let fonts = [
            "assets/fonts/GameFont-Bold.ttf",
            "assets/fonts/GameFont-Regular.ttf",
            "assets/fonts/Rubik-Bold.ttf",
            "assets/fonts/Rubik-Regular.ttf",
        ];

        for path in fonts {
            let bytes = std::fs::read(path).unwrap_or_else(|_| panic!("Шрифт должен существовать: {}", path));
            assert!(bytes.len() > 10000, "Файл шрифта {} слишком мал ({} байт)", path, bytes.len());

            // Проверяем сигнатуру TrueType / OpenType: 0x00010000 или 'OTTO'
            let is_ttf = bytes.starts_with(&[0x00, 0x01, 0x00, 0x00]) || bytes.starts_with(b"OTTO");
            assert!(is_ttf, "Файл {} не является валидным TTF/OTF шрифтом!", path);

            // Проверяем, что файл точно не является HTML-заглушкой
            let header_str = String::from_utf8_lossy(&bytes[..bytes.len().min(128)]);
            assert!(!header_str.contains("<!DOCTYPE"), "Файл {} является HTML-страницей вместо шрифта!", path);
        }
    }

    #[test]
    fn test_sanitize_text_filters_emojis_and_keeps_cyrillic() {
        let mut cache = CleanText::default();
        let plain = "Привет, мир! 100% — №1 «Бой»…";
        assert!(matches!(cache.get(plain), Cow::Borrowed(s) if s == plain));

        let input = "⚙ НАСТРОЙКИ ЗВУКА: 100% | ⚔️ БОЙ ➔ ПОБЕДА! • Привет мир";
        let cleaned = cache.get(input);


        // Должен сохранить кириллицу, проценты, двоеточие, буллеты
        assert!(cleaned.contains("НАСТРОЙКИ ЗВУКА: 100%"));
        assert!(cleaned.contains("• Привет мир"));

        // Должен заменить стрелку и спецсимволы
        assert!(cleaned.contains("->"));
        assert!(!cleaned.contains('➔'));
        assert!(!cleaned.contains('\u{fe0f}'));
    }

    #[test]
    fn repeated_symbol_labels_reuse_storage_and_bound_memory() {
        let mut cache = CleanText::default();
        let first = cache.get("⚔ Босс").as_ptr();
        assert_eq!(cache.get("⚔ Босс").as_ptr(), first);
        for i in 0..CLEAN_CACHE_LIMIT * 2 {
            assert_eq!(cache.get(&format!("▶ {i}")), format!("> {i}"));
        }
        assert!(cache.labels.len() <= CLEAN_CACHE_LIMIT);
        assert_eq!(cache.get("↺ возврат"), "↺ возврат");
    }

    #[test]
    fn test_quantize_font_size_native_crisp_tiers() {
        // Проверяем, что малые размеры рендерятся строго в 1:1 без блюра
        assert_eq!(quantize_font_size(9.0), (9, 1.0));
        assert_eq!(quantize_font_size(10.5), (11, 1.0));
        assert_eq!(quantize_font_size(11.0), (11, 1.0));
        assert_eq!(quantize_font_size(12.0), (12, 1.0));
        assert_eq!(quantize_font_size(13.0), (13, 1.0));
        assert_eq!(quantize_font_size(14.0), (14, 1.0));
        assert_eq!(quantize_font_size(16.0), (16, 1.0));
        assert_eq!(quantize_font_size(18.0), (18, 1.0));

        // Для больших заголовков используются фиксированные базовые тиры
        let (s20, sc20) = quantize_font_size(20.0);
        assert_eq!(s20, 20);
        assert!((sc20 - 1.0).abs() < 0.001);

        let (s24, sc24) = quantize_font_size(24.0);
        assert_eq!(s24, 24);
        assert!((sc24 - 1.0).abs() < 0.001);

        let (s32, sc32) = quantize_font_size(32.0);
        assert_eq!(s32, 32);
        assert!((sc32 - 1.0).abs() < 0.001);
    }
}
