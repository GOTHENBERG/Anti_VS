use super::*;
use crate::ecs::components::inventory::{BossInventory, PerkChoice};
use crate::ecs::world::BossPlayerState;

#[derive(Default)]
pub(super) struct DraftCache {
    cards: [Option<Card>; 4],
    page: usize,
    pending: DisplayText<(bool, usize)>,
}

impl DraftCache {
    pub(super) fn reset_page(&mut self) {
        self.page = 0;
    }
}

struct Card {
    choice: PerkChoice,
    level: Option<u8>,
    width: f32,
    category: &'static str,
    category_size: f32,
    title: String,
    title_width: f32,
    title_size: f32,
    level_tag: String,
    level_width: f32,
    lines: Vec<String>,
    evolution: bool,
    weapon: Option<WeaponType>,
    passive: Option<PassiveType>,
}

fn displayed_level(choice: &PerkChoice, inventory: &BossInventory) -> Option<u8> {
    match choice {
        PerkChoice::UpgradeWeapon(kind) => inventory.get_weapon(*kind).map(|w| w.level),
        PerkChoice::UpgradePassive(kind) => inventory.passives.iter().find(|p| p.kind == *kind).map(|p| p.level),
        _ => None,
    }
}

fn fit_heading(fonts: &GameFonts, text: &str, size: f32, width: f32) -> (f32, f32) {
    let measured = fonts.measure_heading(text, size).width;
    if measured <= width || measured == 0.0 {
        (size, measured)
    } else {
        let size = size * width.max(1.0) / measured;
        (size, fonts.measure_heading(text, size).width)
    }
}

impl Card {
    fn matches(&self, choice: &PerkChoice, level: Option<u8>, width: f32) -> bool {
        self.choice == *choice && self.level == level && self.width == width
    }

    fn new(choice: &PerkChoice, level: Option<u8>, width: f32, fonts: &GameFonts) -> Self {
        let (category, title_str, desc_str, lvl_tag, is_evo, wep_kind, pas_kind) = match choice {
            PerkChoice::EvolveWeapon { to, .. } => {
                let def = get_weapon_def(*to);
                (
                    "ЭВОЛЮЦИЯ СИНТЕЗА",
                    def.name.to_string(),
                    def.description,
                    "МАКСИМУМ".to_string(),
                    true,
                    Some(*to),
                    None,
                )
            }
            PerkChoice::UpgradeWeapon(kind) => {
                let def = get_weapon_def(*kind);

                let (cat, lvl) = if let Some(level) = level {
                    ("УЛУЧШЕНИЕ ОРУЖИЯ", format!("Ур. {} -> {}", level, u16::from(level) + 1))
                } else {
                    ("НОВОЕ ОРУЖИЕ", "НОВОЕ".to_string())
                };
                (
                    cat,
                    def.name.to_string(),
                    def.description,
                    lvl,
                    false,
                    Some(*kind),
                    None,
                )
            }
            PerkChoice::UpgradePassive(kind) => {
                let def = get_passive_def(*kind);

                let is_relic = crate::content::passives::is_legendary_relic(*kind);
                let (cat, lvl) = if let Some(level) = level {
                    if is_relic {
                        (
                            "УЛУЧШЕНИЕ РЕЛИКВИИ",
                            format!("Ур. {} -> {}", level, u16::from(level) + 1),
                        )
                    } else {
                        (
                            "УЛУЧШЕНИЕ ПАССИВКИ",
                            format!("Ур. {} -> {}", level, u16::from(level) + 1),
                        )
                    }
                } else {
                    if is_relic {
                        ("ЛЕГЕНДАРНАЯ РЕЛИКВИЯ", "РЕЛИКВИЯ".to_string())
                    } else {
                        ("НОВАЯ ПАССИВКА", "НОВАЯ".to_string())
                    }
                };
                (
                    cat,
                    def.name.to_string(),
                    def.description,
                    lvl,
                    false,
                    None,
                    Some(*kind),
                )
            }
            PerkChoice::LimitBreakDamage { name, .. } => (
                "ВОЗВЫШЕНИЕ",
                format!("Урон: {}", name),
                "+12% к урону этого оружия",
                "LIMIT BREAK".to_owned(),
                true,
                None,
                None,
            ),
            PerkChoice::LimitBreakCooldown { name, .. } => (
                "ВОЗВЫШЕНИЕ",
                format!("Скорость: {}", name),
                "-6% времени перезарядки",
                "LIMIT BREAK".to_owned(),
                true,
                None,
                None,
            ),
            PerkChoice::LimitBreakProjectiles { name, .. } => (
                "ВОЗВЫШЕНИЕ",
                format!("Снаряды: {}", name),
                "+1 снаряд к каждому залпу",
                "LIMIT BREAK".to_owned(),
                true,
                None,
                None,
            ),
            PerkChoice::LimitBreakTitanVigor => (
                "ВОЗВЫШЕНИЕ",
                "Сила Титана".to_string(),
                "+160 к макс. HP. Восполняет 25% нового максимума HP.",
                "LIMIT BREAK".to_owned(),
                true,
                None,
                None,
            ),
            PerkChoice::LimitBreakAdaptiveArmor => (
                "ВОЗВЫШЕНИЕ",
                "Адаптивная Броня".to_string(),
                "+2 к броне, +3 п. п. к защите от физического урона и огня, до 75%.",
                "LIMIT BREAK".to_owned(),
                true,
                None,
                None,
            ),
            PerkChoice::LimitBreakPredatorSpeed => (
                "ВОЗВЫШЕНИЕ",
                "Скорость Хищника".to_string(),
                "+8% к скорости перемещения",
                "LIMIT BREAK".to_owned(),
                true,
                None,
                None,
            ),
        };

        let (title_size, title_width) = fit_heading(fonts, &title_str, 13.0, width - 16.0);
        let (category_size, _) = fit_heading(fonts, category, 10.0, width - 57.0);
        Self {
            choice: choice.clone(),
            level,
            width,
            category,
            category_size,
            title: title_str,
            title_width,
            title_size,
            level_width: fonts.measure_heading(&lvl_tag, 10.5).width,
            level_tag: lvl_tag,
            lines: fonts.wrap_text(desc_str, 10.0, width - 24.0),
            evolution: is_evo,
            weapon: wep_kind,
            passive: pas_kind,
        }
    }
}

struct DraftLayout {
    per_page: usize,
    pages: usize,
    width: f32,
    height: f32,
    gap: f32,
    card_w: f32,
    card_y: f32,
    title_y: f32,
    previous: Rect,
    next: Rect,
}

impl DraftLayout {
    fn new(width: f32, height: f32, count: usize, queued: bool) -> Self {
        let gap = if width >= 880.0 { 24.0 } else { 8.0 };
        let per_page = (((width - 16.0 + gap) / (194.0 + gap)) as usize).clamp(1, count.max(1));
        let pages = count.div_ceil(per_page);
        let card_w = ((width - 16.0 - (per_page - 1) as f32 * gap) / per_page as f32).clamp(1.0, 236.0);
        let controls_h = if pages > 1 { 28.0 } else { 0.0 };
        let heading_h = 45.0 + if queued { 18.0 } else { 0.0 } + controls_h;
        let title_y = (height - 320.0 - heading_h - 12.0).clamp(24.0, 144.0);
        let card_y = title_y + heading_h;
        let nav_y = card_y - 26.0;
        Self {
            per_page,
            pages,
            width,
            height,
            gap,
            card_w,
            card_y,
            title_y,
            previous: Rect::new(width / 2.0 - 96.0, nav_y, 92.0, 22.0),
            next: Rect::new(width / 2.0 + 4.0, nav_y, 92.0, 22.0),
        }
    }

    fn card(&self, column: usize, shown: usize) -> Rect {
        let total = shown as f32 * self.card_w + shown.saturating_sub(1) as f32 * self.gap;
        Rect::new(
            (self.width - total) / 2.0 + column as f32 * (self.card_w + self.gap),
            self.card_y,
            self.card_w,
            (self.height - self.card_y - 8.0).clamp(1.0, 320.0),
        )
    }
}

pub(super) fn render(
    options: &[PerkChoice],
    boss: &BossPlayerState,
    fonts: &GameFonts,
    textures: &GameTextures,
    cache: &mut DraftCache,
) -> UiInteraction {
    let (w, h) = (screen_width(), screen_height());
    let (mx, my) = mouse_position();
    let click = is_mouse_button_pressed(MouseButton::Left);
    // All actions are owned by the topmost overlay while a choice is pending.
    let mut interaction = UiInteraction {
        is_mouse_over_ui: true,
        ..Default::default()
    };
    draw_rectangle(0.0, 0.0, w, h, Color::new(0.02, 0.02, 0.06, 0.88));
    let relic = boss.pending_relic_choices > 0;
    let pending = if relic {
        boss.pending_relic_choices
    } else {
        boss.pending_level_ups
    };
    let count = options.len().min(4);
    let layout = DraftLayout::new(w, h, count, pending > 1);
    let title = if relic {
        "⚡ ДАР РАЗЛОМА! ВЫБЕРИТЕ РЕЛИКВИЮ"
    } else {
        "НОВЫЙ УРОВЕНЬ! ВЫБЕРИТЕ УЛУЧШЕНИЕ"
    };
    let (size, title_w) = fit_heading(fonts, title, 22.0, w - 16.0);
    fonts.draw_heading(title, (w - title_w) / 2.0, layout.title_y, size, GOLD);
    let sub = if relic && w >= 540.0 {
        "Инфернальный Обелиск повержен! Выберите реликвию мышью или по номеру"
    } else {
        "Выберите карту мышью или по номеру на клавиатуре"
    };
    let sub_size = 12.0 * ((w - 16.0) / fonts.measure_text(sub, 12.0).width).clamp(0.1, 1.0);
    fonts.draw_text(
        sub,
        (w - fonts.measure_text(sub, sub_size).width) / 2.0,
        layout.title_y + 18.0,
        sub_size,
        LIGHTGRAY,
    );
    if pending > 1 {
        let remaining = pending - 1;
        let label = if relic {
            cache.pending.get(
                (relic, pending),
                format_args!("В очереди ещё даров разлома: {remaining}"),
            )
        } else {
            cache
                .pending
                .get((relic, pending), format_args!("В очереди ещё уровней: {remaining}"))
        };
        let sw = fonts.measure_heading(label, 12.0).width;
        fonts.draw_heading(
            label,
            (w - sw) / 2.0,
            layout.title_y + 36.0,
            12.0,
            if relic { PURPLE } else { ORANGE },
        );
    }
    cache.page = cache.page.min(layout.pages.saturating_sub(1));
    if layout.pages > 1 {
        for (rect, label, page) in [
            (layout.previous, "< Назад", cache.page.saturating_sub(1)),
            (layout.next, "Далее >", (cache.page + 1).min(layout.pages - 1)),
        ] {
            let enabled = page != cache.page;
            let hover = enabled && contains_rect(rect, mx, my);
            draw_rectangle(rect.x, rect.y, rect.w, rect.h, Color::new(0.10, 0.11, 0.16, 0.98));
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.0, if hover { GOLD } else { GRAY });
            let sw = fonts.measure_heading(label, 11.0).width;
            fonts.draw_heading(
                label,
                rect.x + (rect.w - sw) / 2.0,
                rect.y + 15.0,
                11.0,
                if enabled { WHITE } else { GRAY },
            );
            if hover && click {
                cache.page = page;
            }
        }
    }
    let first = cache.page * layout.per_page;
    let shown = layout.per_page.min(count.saturating_sub(first));
    let mut selected = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4]
        .iter()
        .take(count)
        .position(|&key| is_key_pressed(key));
    for col in 0..shown {
        let idx = first + col;
        let choice = &options[idx];
        let level = displayed_level(choice, &boss.boss_inventory);
        let rect = layout.card(col, shown);
        let slot = &mut cache.cards[idx];
        if slot.as_ref().is_none_or(|c| !c.matches(choice, level, rect.w)) {
            *slot = Some(Card::new(choice, level, rect.w, fonts));
        }
        let hover = contains_rect(rect, mx, my);
        draw_card(slot.as_ref().unwrap(), idx, rect, hover, fonts, textures);
        if click && hover {
            selected = Some(idx);
        }
    }
    if let Some(idx) = selected {
        interaction.chosen_perk_index = Some(idx as u8);
        interaction.chosen_perk = Some(options[idx].clone());
        cache.reset_page();
    }
    interaction
}

fn draw_card(card: &Card, idx: usize, rect: Rect, is_card_hover: bool, fonts: &GameFonts, textures: &GameTextures) {
    let Rect {
        x: cx,
        y: card_y,
        w: card_w,
        h: card_h,
    } = rect;
    let (wep_kind, pas_kind, is_evo) = (card.weapon, card.passive, card.evolution);
    let is_passive_relic = pas_kind.is_some_and(crate::content::passives::is_legendary_relic);
    // Фон карты
    let card_bg = if is_card_hover {
        Color::new(0.14, 0.12, 0.22, 0.98)
    } else {
        Color::new(0.07, 0.07, 0.12, 0.96)
    };
    let border_col = if is_card_hover {
        GOLD
    } else if is_evo {
        Color::new(0.9, 0.6, 0.2, 0.9)
    } else if wep_kind.is_some() {
        Color::new(0.35, 0.60, 0.85, 0.85)
    } else if is_passive_relic {
        Color::new(0.85, 0.70, 0.20, 0.95)
    } else {
        Color::new(0.65, 0.35, 0.85, 0.85)
    };

    draw_rectangle(cx, card_y, card_w, card_h, card_bg);
    draw_rectangle_lines(
        cx,
        card_y,
        card_w,
        card_h,
        if is_card_hover { 2.5 } else { 1.5 },
        border_col,
    );

    // Бейдж клавиши [ 1 / 2 / 3 ]
    let hotkey_badge = ["[ 1 ]", "[ 2 ]", "[ 3 ]", "[ 4 ]"][idx];
    let hkw = fonts.measure_heading(hotkey_badge, 11.0).width;
    draw_rectangle(
        cx + card_w - hkw - 12.0,
        card_y + 8.0,
        hkw + 8.0,
        16.0,
        Color::new(0.0, 0.0, 0.0, 0.7),
    );
    fonts.draw_heading(
        hotkey_badge,
        cx + card_w - hkw - 8.0,
        card_y + 20.0,
        11.0,
        if is_card_hover { GOLD } else { WHITE },
    );

    // Категория
    fonts.draw_heading(
        card.category,
        cx + 12.0,
        card_y + 20.0,
        card.category_size,
        if is_evo {
            GOLD
        } else if wep_kind.is_some() {
            SKYBLUE
        } else if is_passive_relic {
            GOLD
        } else {
            PURPLE
        },
    );

    // Иконка по центру
    let compact = card_h < 200.0;
    let icon_box_s = if compact {
        0.0
    } else {
        (card_h - 146.0 - card.lines.len() as f32 * 13.0).clamp(0.0, 64.0)
    };
    let icon_box_x = cx + (card_w - icon_box_s) / 2.0;
    let icon_box_y = card_y + 31.0;
    if icon_box_s >= 12.0 {
        draw_rectangle(
            icon_box_x,
            icon_box_y,
            icon_box_s,
            icon_box_s,
            Color::new(0.04, 0.04, 0.08, 0.9),
        );
        draw_rectangle_lines(icon_box_x, icon_box_y, icon_box_s, icon_box_s, 1.2, border_col);

        if let Some(wkind) = wep_kind {
            if let Some(tex) = textures.get_weapon_icon(wkind) {
                draw_texture_ex(
                    tex,
                    icon_box_x + 4.0,
                    icon_box_y + 4.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(icon_box_s - 8.0, icon_box_s - 8.0)),
                        ..Default::default()
                    },
                );
            }
        } else if let Some(pkind) = pas_kind {
            if let Some(tex) = textures.get_passive_icon(pkind) {
                draw_texture_ex(
                    tex,
                    icon_box_x + 4.0,
                    icon_box_y + 4.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(icon_box_s - 8.0, icon_box_s - 8.0)),
                        ..Default::default()
                    },
                );
            }
        } else {
            let radius = (icon_box_s * 0.4).min(14.0);
            draw_circle(
                icon_box_x + icon_box_s * 0.5,
                icon_box_y + icon_box_s * 0.5,
                radius,
                GOLD,
            );
            draw_circle_lines(
                icon_box_x + icon_box_s * 0.5,
                icon_box_y + icon_box_s * 0.5,
                radius,
                2.0,
                WHITE,
            );
        }
    }

    // Название
    let btn_h = if compact { 19.0 } else { 28.0 };
    let btn_y = card_y + card_h - btn_h - if compact { 4.0 } else { 10.0 };
    let title_y = if compact {
        card_y + 37.0
    } else {
        icon_box_y + icon_box_s + 17.0
    };
    fonts.draw_heading(
        &card.title,
        cx + (card_w - card.title_width) / 2.0,
        title_y,
        card.title_size,
        WHITE,
    );
    fonts.draw_heading(
        &card.level_tag,
        cx + (card_w - card.level_width) / 2.0,
        title_y + if compact { 13.0 } else { 17.0 },
        10.5,
        if is_evo { GOLD } else { SKYBLUE },
    );
    let desc_y = title_y + if compact { 27.0 } else { 35.0 };
    let line_spacing = ((btn_y - desc_y - 3.0) / (card.lines.len().saturating_sub(1).max(1) as f32)).clamp(1.0, 13.0);
    let text_size = 10.0 * line_spacing / 13.0;
    for (row, line) in card.lines.iter().enumerate() {
        fonts.draw_text(
            line,
            cx + 12.0,
            desc_y + row as f32 * line_spacing,
            text_size,
            Color::new(0.80, 0.82, 0.90, 0.95),
        );
    }

    // Кнопка ВЫБРАТЬ внизу карты
    let btn_x = cx + 16.0;
    let btn_w = card_w - 32.0;
    let btn_bg = if is_card_hover {
        Color::new(0.55, 0.35, 0.12, 0.95)
    } else {
        Color::new(0.16, 0.18, 0.26, 0.9)
    };
    draw_rectangle(btn_x, btn_y, btn_w, btn_h, btn_bg);
    draw_rectangle_lines(
        btn_x,
        btn_y,
        btn_w,
        btn_h,
        1.2,
        if is_card_hover { GOLD } else { DARKGRAY },
    );
    let pick_txt = ["ВЫБРАТЬ [1]", "ВЫБРАТЬ [2]", "ВЫБРАТЬ [3]", "ВЫБРАТЬ [4]"][idx];
    let ptw = fonts.measure_heading(pick_txt, 11.0).width;
    fonts.draw_heading(
        pick_txt,
        btn_x + (btn_w - ptw) / 2.0,
        btn_y + (btn_h + 10.0) / 2.0,
        11.0,
        if is_card_hover { GOLD } else { WHITE },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_drafts_keep_every_choice_reachable_and_controls_above_cards() {
        for (width, height) in [(320., 240.), (480., 320.), (640., 360.), (800., 600.), (1280., 720.)] {
            for count in 1..=4 {
                for queued in [false, true] {
                    let layout = DraftLayout::new(width, height, count, queued);
                    let mut visited = 0;
                    for page in 0..layout.pages {
                        let shown = (count - visited).min(layout.per_page);
                        for column in 0..shown {
                            let card = layout.card(column, shown);
                            assert!(card.x >= 0. && card.right() <= width && card.bottom() <= height);
                            assert!(card.h >= 110. && card.w >= 194.);
                            assert_eq!(visited, page * layout.per_page + column);
                            if layout.pages > 1 {
                                assert!(!card.overlaps(&layout.previous) && !card.overlaps(&layout.next));
                            }
                            visited += 1;
                        }
                    }
                    assert_eq!(visited, count);
                }
            }
        }
    }

    #[test]
    fn card_cache_invalidates_on_changed_content_item_level_or_width() {
        let choice = PerkChoice::LimitBreakDamage {
            weapon_idx: 0,
            name: "Коса".into(),
        };
        let card = Card {
            choice: choice.clone(),
            level: Some(4),
            width: 194.0,
            category: "",
            category_size: 10.,
            title: String::new(),
            title_width: 0.,
            title_size: 13.,
            level_tag: String::new(),
            level_width: 0.,
            lines: Vec::new(),
            evolution: false,
            weapon: None,
            passive: None,
        };
        assert!(card.matches(&choice, Some(4), 194.));
        assert!(!card.matches(&choice, Some(5), 194.));
        assert!(!card.matches(&choice, Some(4), 236.));
        let renamed = PerkChoice::LimitBreakDamage {
            weapon_idx: 0,
            name: "Луч".into(),
        };
        assert!(!card.matches(&renamed, Some(4), 194.));
    }
}
