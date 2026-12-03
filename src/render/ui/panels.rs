use super::*;
use super::data::{DisplayText, rounded_key};

#[derive(Default)]
pub(super) struct PanelCache {
    item: Option<(ItemPanelKey, ItemPanel)>,
    balance: DisplayText<u64>,
    income: DisplayText<u64>,
    spent: DisplayText<u64>,
    spawned: DisplayText<usize>,
    performance: DisplayText<(i32, usize)>,
}

#[derive(PartialEq)]
enum ItemPanelKey {
    Weapon { kind: WeaponType, level: u8, evolved: bool, limit: u32, bonus: u32, damage: u64, cooldown: u64, width: u32 },
    Passive(PassiveType, u8, u32),
}

struct ItemPanel {
    title: String,
    title_color: Color,
    border: Color,
    background: Color,
    rows: Vec<(String, f32, Color, f32)>,
    height: f32,
}

impl ItemPanel {
    fn new(title: String, title_color: Color, border: Color, background: Color) -> Self {
        Self { title, title_color, border, background, rows: Vec::new(), height: 28.0 }
    }

    fn paragraph(&mut self, fonts: &GameFonts, text: &str, width: f32, size: f32, color: Color) {
        self.height += 6.0;
        for line in fonts.wrap_text(text, size, width - 24.0) {
            self.height += size + 2.0;
            self.rows.push((line, size, color, self.height));
        }
    }

    fn draw(&self, anchor: Vec2, view: Vec2, width: f32, fonts: &GameFonts) {
        let height = self.height + 10.0;
        let x = (anchor.x + 19.0 - width * 0.5).clamp(2.0, (view.x - width - 2.0).max(2.0));
        let y = (anchor.y + 36.0).clamp(2.0, (view.y - height - 2.0).max(2.0));
        draw_rectangle(x, y, width, height, self.background);
        draw_rectangle_lines(x, y, width, height, 2.0, self.border);
        fonts.draw_heading(&self.title, x + 12.0, y + 22.0, 15.0, self.title_color);
        for (line, size, color, baseline) in &self.rows {
            fonts.draw_text(line, x + 12.0, y + baseline, *size, *color);
        }
    }
}

impl PanelCache {
    fn item(&mut self, key: ItemPanelKey, build: impl FnOnce() -> ItemPanel) -> &ItemPanel {
        if self.item.as_ref().is_none_or(|(old, _)| old != &key) {
            self.item = Some((key, build()));
        }
        &self.item.as_ref().unwrap().1
    }
}

pub(super) enum HoverTooltip<'a> {
    Weapon(&'a WeaponSlot, f32, f32),
    Passive(&'a PassiveSlot, f32, f32),
    WallWidget(f32, f32),
    SoulsPlaque(f32, f32),
    AltarButton {
        tier: u8,
        hotkey: &'static str,
        bx: f32,
        by: f32,
    },
}

/// Всплывающая подсказка для плашки Очков Душ и Инкама
pub(super) fn draw_souls_plaque_tooltip(
    px: f32,
    py: f32,
    screen_w: f32,
    fonts: &GameFonts,
    world: &MatchView<'_>,
    director: &crate::ecs::world::DirectorState,
    cache: &mut PanelCache,
) {
    let card_w = 320.0;
    let card_h = 160.0;
    let card_x = (px - card_w - 12.0).clamp(10.0, screen_w - card_w - 10.0);
    let card_y = (py - card_h - 8.0).max(10.0);

    draw_rectangle(card_x, card_y, card_w, card_h, Color::new(0.06, 0.06, 0.12, 0.96));
    draw_rectangle_lines(card_x, card_y, card_w, card_h, 2.0, GOLD);

    fonts.draw_heading("КАЗНА И ЭКОНОМИКА ДИРЕКТОРА", card_x + 12.0, card_y + 22.0, 15.0, GOLD);
    let altar_count = world.structures.iter().filter(|s| crate::content::structures::is_altar_structure_type(s.structure_type) && s.health.is_alive()).count();
    let total_income = director.income_rate + (altar_count as f32 * 3.0);
    let fps = get_fps();
    fonts.draw_text(cache.balance.get(rounded_key(director.points, 1.), format_args!("• Текущий баланс: {:.0} Очков Душ", director.points)), card_x + 12.0, card_y + 44.0, 12.5, WHITE);
    fonts.draw_text(cache.income.get(rounded_key(total_income, 10.), format_args!("• Суммарный доход: +{:.1} / 2с (Базовый + Алтари)", total_income)), card_x + 12.0, card_y + 64.0, 12.5, GREEN);
    fonts.draw_text(cache.spent.get(rounded_key(director.total_points_spent, 1.), format_args!("• Всего потрачено: {:.0} душ за матч", director.total_points_spent)), card_x + 12.0, card_y + 84.0, 12.0, LIGHTGRAY);
    fonts.draw_text(cache.spawned.get(director.total_mobs_spawned, format_args!("• Всего призвано: {} монстров", director.total_mobs_spawned)), card_x + 12.0, card_y + 104.0, 12.0, SKYBLUE);
    fonts.draw_text(cache.performance.get((fps, world.mobs.len()), format_args!("• Производительность: {} FPS | На поле: {}", fps, world.mobs.len())), card_x + 12.0, card_y + 124.0, 12.0, YELLOW);
    fonts.draw_text("Совет: Каждая трата душ навсегда ускоряет доход на +2%!", card_x + 12.0, card_y + 146.0, 11.0, GRAY);
}

/// Всплывающая подсказка для кнопки постройки Алтаря Крови
pub(super) fn draw_altar_button_tooltip(
    tier: u8,
    hotkey: &str,
    bx: f32,
    by: f32,
    screen_w: f32,
    fonts: &GameFonts,
    director: &crate::ecs::world::DirectorState,
) {
    let config = crate::content::mobs::get_squad_config(tier);
    let card_w = 340.0;
    let card_h = 168.0;
    let card_x = (bx + 35.0 - card_w * 0.5).clamp(10.0, screen_w - card_w - 10.0);
    let card_y = (by - card_h - 10.0).max(10.0);

    draw_rectangle(card_x, card_y, card_w, card_h, Color::new(0.07, 0.06, 0.12, 0.98));
    let altar_cooldown = director.altar_cooldown_for_tier(tier);
    let altar_cost = crate::content::structures::altar_cost(tier);
    let is_unlocked = director.total_points_spent >= config.unlock_spent_threshold;
    let affordable = director.points >= altar_cost;
    let can_build = is_unlocked && affordable && altar_cooldown <= 0.0;

    let border_color = if can_build { GOLD } else if altar_cooldown > 0.0 { Color::new(0.9, 0.35, 0.3, 0.95) } else { PURPLE };
    draw_rectangle_lines(card_x, card_y, card_w, card_h, 2.0, border_color);

    // Заголовок
    let title = format!("АЛТАРЬ КРОВИ: {} [ТИР {}]", config.name.to_uppercase(), tier);
    fonts.draw_heading(&title, card_x + 12.0, card_y + 22.0, 13.5, GOLD);

    // Управление
    let ctrl_hint = format!("• Горячая клавиша: [{}] или клик ЛКМ", hotkey);
    fonts.draw_text(&ctrl_hint, card_x + 12.0, card_y + 42.0, 11.5, YELLOW);

    // Характеристики
    let spawn_int = crate::content::structures::altar_spawn_interval(tier);
    let stats = format!("• Стоимость: {:.0} Душ | Откат: {:.0}с | Спавн: каждые {:.1}с", altar_cost, crate::content::structures::altar_cooldown(tier), spawn_int);
    fonts.draw_text(&stats, card_x + 12.0, card_y + 62.0, 11.0, WHITE);

    // Эффекты
    fonts.draw_text("• Призыв: Непрерывно спавнит бойцов для каждого живого Босса", card_x + 12.0, card_y + 82.0, 10.5, SKYBLUE);
    fonts.draw_text("• Аура исцеления: Лечит мобов в радиусе 180px на +35 HP / 3с", card_x + 12.0, card_y + 100.0, 10.5, GREEN);
    fonts.draw_text("• Экономика: Приносит +3 Душ/сек пассивного дохода Директору", card_x + 12.0, card_y + 118.0, 10.5, Color::new(0.85, 0.65, 1.0, 1.0));

    // Статус
    if can_build {
        fonts.draw_heading("[ГОТОВ] К ПОСТРОЙКЕ! Нажмите Ctrl+Q..F или кликните ЛКМ", card_x + 12.0, card_y + 144.0, 11.0, GREEN);
    } else if altar_cooldown > 0.0 {
        fonts.draw_heading(&format!("[ОТКАТ] Перезарядка: осталось {:.1} сек", altar_cooldown), card_x + 12.0, card_y + 144.0, 11.0, ORANGE);
    } else if !is_unlocked {
        fonts.draw_heading(&format!("[БЛОК] Заблокировано: нужно потратить ещё {:.0} душ", config.unlock_spent_threshold - director.total_points_spent), card_x + 12.0, card_y + 144.0, 11.0, RED);
    } else {
        fonts.draw_heading(&format!("[ЦЕНА] Недостаточно душ: не хватает {:.0} душ", altar_cost - director.points), card_x + 12.0, card_y + 144.0, 11.0, Color::new(1.0, 0.4, 0.4, 1.0));
    }
}

/// Всплывающая подсказка для виджета Стены-Баррикады
pub(super) fn draw_wall_widget_tooltip(ww_x: f32, ww_y: f32, size: Vec2, fonts: &GameFonts) {
    let card_w = 370.0;
    let card_h = 168.0;
    let card_x = (ww_x - card_w - 12.0).clamp(10.0, size.x - card_w - 10.0);
    let card_y = (ww_y - 20.0).clamp(10.0, size.y - card_h - 10.0);

    draw_rectangle(card_x, card_y, card_w, card_h, Color::new(0.06, 0.06, 0.12, 0.96));
    draw_rectangle_lines(card_x, card_y, card_w, card_h, 2.0, Color::new(0.4, 0.7, 0.9, 0.95));

    fonts.draw_heading("БАРРИКАДА (50x50 px)", card_x + 12.0, card_y + 22.0, 15.0, GOLD);
    fonts.draw_text("• Постройка: Клик [ЛКМ] или клавиша [B], затем [ЛКМ] на арене", card_x + 12.0, card_y + 44.0, 11.0, WHITE);
    let cost_str = format!("• Стоимость: {:.0} Душ | Кулдаун: {:.1} сек | Время жизни: 60 сек", crate::content::structures::WALL_COST, crate::content::structures::WALL_MAX_COOLDOWN);
    fonts.draw_text(&cost_str, card_x + 12.0, card_y + 64.0, 11.0, YELLOW);
    fonts.draw_text("• Физический барьер: Босс не может пройти сквозь стену!", card_x + 12.0, card_y + 84.0, 11.0, SKYBLUE);
    fonts.draw_text("• Тактика: Ограждайте Алтари, запирайте босса в узких проходах", card_x + 12.0, card_y + 104.0, 11.0, GREEN);
    let wall_hp_str = format!("• Прочность: {:.0} HP (Броня: 14) | Рывок босса наносит 160 урона", crate::content::structures::WALL_BASE_HP);
    fonts.draw_text(&wall_hp_str, card_x + 12.0, card_y + 124.0, 11.0, LIGHTGRAY);
    fonts.draw_text("• Разрушение боссом: Даёт боссу +15 XP", card_x + 12.0, card_y + 146.0, 11.0, ORANGE);
}

/// Всплывающая подсказка для оружия Босса
pub(super) fn draw_weapon_tooltip(w: &WeaponSlot, sx: f32, sy: f32, view: Vec2, fonts: &GameFonts, cache: &mut PanelCache) {
    let width = (view.x - 20.0).clamp(1.0, 380.0);
    let key = ItemPanelKey::Weapon {
        kind: w.kind, level: w.level, evolved: w.is_evolved, limit: w.limit_break_level, bonus: w.bonus_projectiles,
        damage: rounded_key(w.damage, 1.0), cooldown: rounded_key(w.base_cooldown, 100.0), width: width.to_bits(),
    };
    cache.item(key, || weapon_panel(w, fonts, width)).draw(vec2(sx, sy), view, width, fonts);
}

fn weapon_panel(w: &WeaponSlot, fonts: &GameFonts, width: f32) -> ItemPanel {
    let def = get_weapon_def(w.kind);
    let border_color = if w.is_evolved { GOLD } else { SKYBLUE };
    let title = if w.limit_break_level > 0 {
        format!("{} [MAX +{}]", def.name, w.limit_break_level)
    } else {
        format!("{} [Ур. {}/8]", def.name, w.level)
    };
    let mut panel = ItemPanel::new(title, border_color, border_color, Color::new(0.06, 0.08, 0.14, 0.96));

    let dmg_type_str = match def.damage_type {
        crate::ecs::components::combat::DamageType::Physical => "Физический",
        crate::ecs::components::combat::DamageType::Fire => "Огненный",
        crate::ecs::components::combat::DamageType::Ice => "Ледяной",
        crate::ecs::components::combat::DamageType::Holy => "Святой",
        crate::ecs::components::combat::DamageType::True => "Чистый (True)",
        _ => "Обычный",
    };
    let stats_text = format!("Урон: {:.0} ({}) | Кулдаун: {:.2}с", w.damage, dmg_type_str, w.base_cooldown);
    panel.paragraph(fonts, &stats_text, width, 12.0, WHITE);

    panel.paragraph(fonts, def.description, width, 11.5, LIGHTGRAY);

    use crate::content::weapons::{EvolutionRecipe, evolution_for_base};
    if w.is_evolved {
        panel.paragraph(fonts, "Совершенное оружие", width, 11.5, GOLD);
    } else if let Some(recipe) = evolution_for_base(w.kind) {
        let catalyst = get_passive_def(recipe.passive);
        let evolved = get_weapon_def(recipe.evolved);
        panel.paragraph(fonts, &format!("Ур. {} + {} → {}", EvolutionRecipe::WEAPON_LEVEL, catalyst.name, evolved.name), width, 11.5, YELLOW);
    }
    panel.paragraph(fonts, "Кликните на слот или значок [i] для детального Древа Синтеза!", width, 10.5, GOLD);
    panel
}

/// Всплывающая подсказка для пассивного предмета Босса
pub(super) fn draw_passive_tooltip(p: &PassiveSlot, sx: f32, sy: f32, view: Vec2, fonts: &GameFonts, cache: &mut PanelCache) {
    let width = (view.x - 20.0).clamp(1.0, 400.0);
    let key = ItemPanelKey::Passive(p.kind, p.level, width.to_bits());
    cache.item(key, || passive_panel(p, fonts, width)).draw(vec2(sx, sy), view, width, fonts);
}

fn passive_panel(p: &PassiveSlot, fonts: &GameFonts, width: f32) -> ItemPanel {
    let def = get_passive_def(p.kind);
    let title = format!("{} [Ур. {}/5]", def.name, p.level);
    let mut panel = ItemPanel::new(title, GOLD, PURPLE, Color::new(0.08, 0.06, 0.14, 0.96));

    panel.paragraph(fonts, def.description, width, 11.5, LIGHTGRAY);
    for recipe in crate::content::weapons::evolution_for_passive(p.kind) {
        let base = get_weapon_def(recipe.base);
        let evolved = get_weapon_def(recipe.evolved);
        panel.paragraph(fonts, &format!("{} → {}", base.name, evolved.name), width, 11.5, YELLOW);
    }
    panel
}

/// Всплывающая подсказка при наведении на объекты на карте
pub(super) fn draw_world_entity_tooltip(
    screen_pos: Vec2,
    lines: &[(&str, Color)],
    screen_w: f32,
    screen_h: f32,
    fonts: &GameFonts,
) {
    let card_w = lines.iter().enumerate().fold(340.0_f32, |width, (i, (line, _))| {
        let measured = if i == 0 {
            fonts.measure_heading(line, 14.0)
        } else {
            fonts.measure_text(line, 12.0)
        };
        width.max(measured.width + 20.0)
    }).min(screen_w - 20.0);
    let card_h = (lines.len() as f32 * 22.0) + 16.0;
    let card_x = (screen_pos.x + 16.0).clamp(10.0, screen_w - card_w - 10.0);
    let card_y = (screen_pos.y - card_h - 12.0).clamp(10.0, screen_h - card_h - 10.0);

    draw_rectangle(card_x, card_y, card_w, card_h, Color::new(0.05, 0.05, 0.10, 0.95));
    draw_rectangle_lines(card_x, card_y, card_w, card_h, 1.5, WHITE);

    for (i, (text, color)) in lines.iter().enumerate() {
        if i == 0 {
            fonts.draw_heading(text, card_x + 10.0, card_y + 20.0, 14.0, *color);
        } else {
            fonts.draw_text(text, card_x + 10.0, card_y + 20.0 + (i as f32 * 21.0), 12.0, *color);
        }
    }
}
