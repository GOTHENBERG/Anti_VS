use macroquad::prelude::*;
use crate::content::mobs::get_squad_config;
use crate::ecs::world::MatchView;
use crate::render::font::GameFonts;
use crate::render::textures::GameTextures;

/// Результат взаимодействия с досье
pub struct DossierResult {
    pub close_requested: bool,
    pub summon_requested: bool,
}

/// Отрисовывает детальное досье моба (интерактивную энциклопедию-википедию)
pub fn draw_mob_dossier(
    tier: u8,
    world: &MatchView<'_>,
    fonts: &GameFonts,
    textures: &GameTextures,
) -> DossierResult {
    let screen_w = screen_width();
    let screen_h = screen_height();
    let (mx, my) = mouse_position();
    let time = get_time() as f32;

    // Затемнение игрового поля
    draw_rectangle(0.0, 0.0, screen_w, screen_h, Color::new(0.0, 0.0, 0.0, 0.82));

    let modal_w = (screen_w - 100.0).clamp(940.0, 1160.0);
    let modal_h = (screen_h - 70.0).clamp(560.0, 660.0);
    let x = (screen_w - modal_w) / 2.0;
    let y = (screen_h - modal_h) / 2.0;

    // Окно досье
    draw_rectangle(x, y, modal_w, modal_h, Color::new(0.07, 0.07, 0.11, 0.98));
    draw_rectangle_lines(x, y, modal_w, modal_h, 2.5, Color::new(0.85, 0.65, 0.20, 1.0));

    // Верхний заголовок
    draw_rectangle(x, y, modal_w, 44.0, Color::new(0.12, 0.12, 0.18, 1.0));
    draw_rectangle_lines(x, y, modal_w, 44.0, 1.5, DARKGRAY);

    let config = get_squad_config(tier);
    let title = format!("ТАКТИЧЕСКОЕ ДОСЬЕ: {} [ТИР {}]", config.name.to_uppercase(), tier);
    fonts.draw_heading(&title, x + 24.0, y + 29.0, 16.0, GOLD);

    // Кнопка закрытия [ X ]
    let close_btn_w = 40.0;
    let close_btn_h = 32.0;
    let close_btn_x = x + modal_w - close_btn_w - 10.0;
    let close_btn_y = y + 6.0;
    let is_close_hover = mx >= close_btn_x && mx <= close_btn_x + close_btn_w && my >= close_btn_y && my <= close_btn_y + close_btn_h;
    draw_rectangle(close_btn_x, close_btn_y, close_btn_w, close_btn_h, if is_close_hover { RED } else { Color::new(0.2, 0.1, 0.1, 0.9) });
    draw_rectangle_lines(close_btn_x, close_btn_y, close_btn_w, close_btn_h, 1.5, WHITE);
    let cw = fonts.measure_heading("X", 18.0).width;
    fonts.draw_heading("X", close_btn_x + (close_btn_w - cw) / 2.0, close_btn_y + 23.0, 18.0, WHITE);

    let close_requested = is_key_pressed(KeyCode::Escape) || (is_mouse_button_pressed(MouseButton::Left) && is_close_hover);
    let mut summon_requested = false;

    // Сетка: Левая колонка (Портрет + Призыв) и Правая колонка (Вики-статы + Лор)
    let left_w = 320.0;
    let left_x = x + 24.0;
    let right_x = left_x + left_w + 24.0;
    let right_w = modal_w - left_w - 72.0;
    let content_y = y + 60.0;

    // 1. Левая колонка: Окно 3D/HD портрета существа
    let portrait_h = 240.0;
    draw_rectangle(left_x, content_y, left_w, portrait_h, Color::new(0.04, 0.04, 0.07, 0.95));
    draw_rectangle_lines(left_x, content_y, left_w, portrait_h, 2.0, Color::new(0.4, 0.25, 0.5, 0.8));

    // Магический круг призыва под ногами спрайта
    let center_px = left_x + left_w / 2.0;
    let center_py = content_y + portrait_h / 2.0 + 35.0;
    let ring_pulse = (time * 3.0).sin() * 4.0;
    draw_ellipse(center_px, center_py, 65.0 + ring_pulse, 24.0 + ring_pulse * 0.35, 0.0, Color::new(0.5, 0.1, 0.6, 0.35));
    draw_ellipse_lines(center_px, center_py, 65.0 + ring_pulse, 24.0 + ring_pulse * 0.35, 0.0, 1.5, PURPLE);

    // Отрисовка спрайта моба
    if let Some(mob_tex) = textures.get_mob_texture(tier, 0) {
        let mob_render_size = if tier == 17 || tier == 18 {
            165.0
        } else if tier == 8 || tier == 16 {
            135.0
        } else if tier == 4 || tier == 7 || tier == 12 || tier == 15 {
            115.0
        } else {
            90.0
        };
        let (pw, ph) = if tier == 2 || tier == 10 {
            (mob_render_size * 1.35, mob_render_size * 0.75)
        } else {
            (mob_render_size, mob_render_size)
        };
        let float_y = (time * 4.0).sin() * 5.0;
        draw_texture_ex(
            mob_tex,
            center_px - pw / 2.0,
            center_py - ph - 5.0 + float_y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::new(pw, ph)),
                ..Default::default()
            },
        );
    }

    // Подпись класса моба
    let class_str = match tier {
        1 => "Класс: Легкая пехота (Мясной щит)",
        2 => "Класс: Быстрая кавалерия (Анти-медитация)",
        3 => "Класс: Магический стрелок (Дальний бой)",
        4 => "Класс: Осадный голем (Тяжелый танк)",
        5 => "Класс: Осадный камикадзе (Сплэш-урон)",
        6 => "Класс: Теневой ассасин (Телепортация)",
        7 => "Класс: Инфернальный артиллерист (Огонь)",
        8 => "Класс: Инфернальный Титан (Мини-босс)",
        9 => "Класс: Дред-Фаланга (Непробиваемый строй)",
        10 => "Класс: Адские Церберы (Огненная стая)",
        11 => "Класс: Архикультисты Бездны (Снайперы)",
        12 => "Класс: Обсидиановые Колоссы (Сверхтяжелый танк)",
        13 => "Класс: Проклятые Мучители (Ядерный подрыв)",
        14 => "Класс: Призрачные Ловчие (Фазовый сдвиг)",
        15 => "Класс: Солнечные Архонты (Испепеляющая плазма)",
        16 => "Класс: Аватар Забвения (Колосс Бездны)",
        17 => "Класс: Владыка Пустоты (Исполин Бездны)",
        18 => "Класс: Архидемон Инферно (Исполин Пламени)",
        _ => "Класс: Существо Инферно",
    };
    fonts.draw_heading(class_str, left_x + 8.0, content_y + portrait_h - 14.0, 13.0, SKYBLUE);

    // Блок стоимости и параметров призыва
    let summon_box_y = content_y + portrait_h + 16.0;
    let summon_box_h = modal_h - (summon_box_y - y) - 24.0;
    draw_rectangle(left_x, summon_box_y, left_w, summon_box_h, Color::new(0.10, 0.10, 0.15, 0.95));
    draw_rectangle_lines(left_x, summon_box_y, left_w, summon_box_h, 1.5, GRAY);

    let director = world.directors.first();
    let is_unlocked = director.map_or(false, |d| d.total_points_spent >= config.unlock_spent_threshold);
    let can_afford = director.map_or(false, |d| d.points >= config.cost);

    fonts.draw_heading("ПАРАМЕТРЫ ПРИЗЫВА", left_x + 14.0, summon_box_y + 24.0, 14.0, GOLD);
    let cost_str = format!("• Стоимость: {:.0}", config.cost);
    fonts.draw_text(&cost_str, left_x + 14.0, summon_box_y + 48.0, 13.0, if can_afford { GREEN } else { RED });
    let cw = fonts.measure_text(&cost_str, 13.0).width;
    if let Some(sm_tex) = textures.soul_ethereal_sm.as_ref() {
        draw_texture_ex(sm_tex, left_x + 16.0 + cw, summon_box_y + 37.0, WHITE, DrawTextureParams { dest_size: Some(Vec2::new(14.0, 14.0)), ..Default::default() });
    }

    let count_str = format!("• Размер отряда: {} существ", config.count);
    fonts.draw_text(&count_str, left_x + 14.0, summon_box_y + 68.0, 12.5, WHITE);

    let cd_str = "• Время призыва: Мгновенно (Кулдаун снят)";
    fonts.draw_text(cd_str, left_x + 14.0, summon_box_y + 88.0, 12.0, YELLOW);

    let inc_str = format!("• Прирост дохода: +{:.2}", config.cost * 0.02);
    fonts.draw_text(&inc_str, left_x + 14.0, summon_box_y + 108.0, 12.5, SKYBLUE);
    let iw = fonts.measure_text(&inc_str, 12.5).width;
    if let Some(sm_tex) = textures.soul_ethereal_sm.as_ref() {
        draw_texture_ex(sm_tex, left_x + 16.0 + iw, summon_box_y + 97.0, WHITE, DrawTextureParams { dest_size: Some(Vec2::new(14.0, 14.0)), ..Default::default() });
    }
    fonts.draw_text("/ 2 сек", left_x + 34.0 + iw, summon_box_y + 108.0, 11.5, SKYBLUE);

    let total_spawned = director.map_or(0, |d| d.total_mobs_spawned);
    let stats_match = format!("• Всего на поле боя: {} (Призвано: {})", world.mobs.len(), total_spawned);
    fonts.draw_text(&stats_match, left_x + 14.0, summon_box_y + 128.0, 11.5, LIGHTGRAY);

    // Большая кнопка призыва
    let s_btn_w = left_w - 28.0;
    let s_btn_h = 44.0;
    let s_btn_x = left_x + 14.0;
    let s_btn_y = summon_box_y + summon_box_h - s_btn_h - 14.0;

    let s_hover = mx >= s_btn_x && mx <= s_btn_x + s_btn_w && my >= s_btn_y && my <= s_btn_y + s_btn_h;
    let s_bg = if !is_unlocked {
        Color::new(0.2, 0.1, 0.1, 0.8)
    } else if can_afford {
        if s_hover { Color::new(0.22, 0.55, 0.28, 1.0) } else { Color::new(0.14, 0.40, 0.20, 1.0) }
    } else {
        Color::new(0.25, 0.20, 0.20, 0.9)
    };
    let s_border = if is_unlocked && can_afford { GREEN } else { GRAY };

    draw_rectangle(s_btn_x, s_btn_y, s_btn_w, s_btn_h, s_bg);
    draw_rectangle_lines(s_btn_x, s_btn_y, s_btn_w, s_btn_h, 2.0, s_border);

    let btn_label = if !is_unlocked {
        format!("ТРЕБУЕТ {:.0} ДУШ ТРАТ", config.unlock_spent_threshold)
    } else if can_afford {
        format!("ПРИЗВАТЬ ОТРЯД [{}]", tier)
    } else {
        format!("НЕДОСТАТОЧНО ДУШ ({:.0})", config.cost)
    };
    let bw = fonts.measure_heading(&btn_label, 14.0).width;
    fonts.draw_heading(&btn_label, s_btn_x + (s_btn_w - bw) / 2.0, s_btn_y + 28.0, 14.0, WHITE);

    if is_mouse_button_pressed(MouseButton::Left) && s_hover && is_unlocked && can_afford {
        summon_requested = true;
    }

    // 2. Правая колонка: Энциклопедическая статья (Википедия моба)
    // 2.1 Таблица характеристик и Сопротивлений
    let stats_box_h = 170.0;
    draw_rectangle(right_x, content_y, right_w, stats_box_h, Color::new(0.09, 0.09, 0.13, 0.95));
    draw_rectangle_lines(right_x, content_y, right_w, stats_box_h, 1.5, Color::new(0.35, 0.4, 0.5, 0.8));

    fonts.draw_heading("БАЗОВЫЕ БОЕВЫЕ ХАРАКТЕРИСТИКИ И РЕЗИСТЫ", right_x + 16.0, content_y + 22.0, 14.0, GOLD);

    let base_stats = crate::content::mobs::get_mob_base_stats(tier);
    let (hp_val, spd_val, spd_note, dmg_val, dmg_t_name, atk_spd_str, atk_range_str, arm_val, kb_res_str, xp_drop) = match tier {
        1 => (base_stats.base_hp, 105.0, "(Босс: 115)", 7.0, "Физ. контакт", "1.0 уд/сек (7 DPS)", "24 px (Ближний бой)", 0.0, "0%", 8),
        2 => (base_stats.base_hp, 160.0, "(+39% быстрее босса!)", 12.0, "Физ. наскок", "1.0 уд/сек (12 DPS)", "26 px (Ближний бой)", 1.0, "15%", 20),
        3 => (base_stats.base_hp, 80.0, "(Кайтинг)", 16.0, "Темная магия", "1 выстр / 2.0 сек", "320 px (Дальний бой)", 2.0, "0%", 45),
        4 => (base_stats.base_hp, 52.0, "(Монолит)", 32.0, "Физ + Замедление", "1.0 уд/сек (32 DPS)", "36 px (Ближний бой)", 14.0, "100% (ИММУН)", 130),
        5 => (base_stats.base_hp, 185.0, "(Сверхзвук)", 220.0, "Чистый сплэш", "Мгновенно при контакте", "95 px (Радиус взрыва)", 2.0, "0%", 160),
        6 => (base_stats.base_hp, 140.0, "(Стремительный)", 42.0, "Физ / Тьма", "1.0 уд/с + Скачок 4.5с", "30 px (Телепорт >320px)", 8.0, "30%", 240),
        7 => (base_stats.base_hp, 95.0, "(Артиллерия)", 55.0, "Огненный шар", "1 выстр / 2.2 сек", "360 px (Дальний бой)", 10.0, "20%", 420),
        8 => (base_stats.base_hp, 68.0, "(Титан орды)", 95.0, "Чистый урон (True)", "1.0 уд/с + Волна 2.8с", "50 px (Волна 420 px)", 24.0, "100% (ИММУН)", 1200),
        9 => (base_stats.base_hp, 115.0, "(Равен боссу)", 24.0, "Обсидиановый удар", "1.0 уд/сек (24 DPS)", "28 px (Ближний бой)", 6.0, "100% (ИММУН)", 35),
        10 => (base_stats.base_hp, 180.0, "(+56% быстрее босса!)", 38.0, "Огненные челюсти", "1.2 уд/сек (45 DPS)", "30 px (Ближний бой)", 4.0, "25%", 85),
        11 => (base_stats.base_hp, 90.0, "(Снайпер)", 48.0, "Сгусток Бездны", "1 выстр / 1.6 сек", "380 px (Дальний бой)", 6.0, "10%", 180),
        12 => (base_stats.base_hp, 58.0, "(Бастион 2030 HP)", 85.0, "Обсидиановый молот", "1.0 уд/сек (85 DPS)", "44 px (Ближний бой)", 30.0, "100% (ИММУН)", 550),
        13 => (base_stats.base_hp, 205.0, "(Ракета 205 px/с)", 550.0, "Ядерный чистый сплэш", "Мгновенно при контакте", "120 px (Радиус взрыва)", 8.0, "100% (ИММУН)", 650),
        14 => (base_stats.base_hp, 155.0, "(Высший ассасин)", 110.0, "Клинок Забвения", "1.2 уд/с + Фаза 3.0с", "36 px (Сквозь преграды)", 16.0, "40%", 950),
        15 => (base_stats.base_hp, 110.0, "(Падший серафим)", 140.0, "Солнечная кара", "1 выстр / 1.8 сек", "440 px (Дальний бой)", 22.0, "35%", 1500),
        _ => (base_stats.base_hp, 75.0, "(Владыка Бездны)", 280.0, "Сокрушительный True", "1.0 уд/с + Волна 2.4с", "65 px (Волна 500 px)", 45.0, "100% (ИММУН)", 3600),
    };

    let col1_x = right_x + 16.0;
    let col2_x = right_x + right_w * 0.50;

    // Левая колонка боевых статов
    let h_t = format!("• Здоровье: {:.0} HP", hp_val);
    let s_t = format!("• Скорость бега: {:.0} px/сек {}", spd_val, spd_note);
    let d_t = format!("• Урон: {:.0} ({})", dmg_val, dmg_t_name);
    let as_t = format!("• Скорость атаки: {}", atk_spd_str);
    let ar_t = format!("• Дальность атаки: {}", atk_range_str);
    let a_t = format!("• Плоская броня: {:.0} ед. | Отброс: {}", arm_val, kb_res_str);

    fonts.draw_text(&h_t, col1_x, content_y + 42.0, 12.0, WHITE);
    fonts.draw_text(&s_t, col1_x, content_y + 61.0, 12.0, SKYBLUE);
    fonts.draw_text(&d_t, col1_x, content_y + 80.0, 12.0, GOLD);
    fonts.draw_text(&as_t, col1_x, content_y + 99.0, 12.0, YELLOW);
    fonts.draw_text(&ar_t, col1_x, content_y + 118.0, 12.0, WHITE);
    fonts.draw_text(&a_t, col1_x, content_y + 137.0, 12.0, LIGHTGRAY);

    let (res_phys, res_fire, res_ice, res_holy, res_poison) = match tier {
        1 => ("+5%", "0%", "0%", "-25% (Нежить)", "0%"),
        2 => ("+10%", "0%", "0%", "-20%", "0%"),
        3 => ("+15%", "+20%", "-10%", "-40% (Слабость)", "0%"),
        4 => ("+35%", "-50% (Уязвим)", "100% (ИММУН)", "0%", "+50%"),
        5 => ("+10%", "+50%", "0%", "0%", "0%"),
        6 => ("+25%", "+20%", "+20%", "-10%", "0%"),
        7 => ("+20%", "100% (ИММУН)", "-40% (Уязвим)", "0%", "+50%"),
        8 => ("+45%", "+30%", "+30%", "-20%", "0%"),
        9 => ("+25%", "+10%", "+10%", "-20%", "0%"),
        10 => ("+20%", "+50%", "0%", "-15%", "0%"),
        11 => ("+25%", "+10%", "+10%", "-30%", "0%"),
        12 => ("+55%", "-30% (Уязвим)", "+80%", "0%", "+50%"),
        13 => ("+20%", "+10%", "+10%", "0%", "0%"),
        14 => ("+40%", "+30%", "+30%", "-15%", "0%"),
        15 => ("+35%", "100% (ИММУН)", "-20%", "0%", "+50%"),
        _ => ("+65%", "+50%", "+50%", "-10%", "+50%"),
    };

    // Правая колонка резистов
    fonts.draw_heading("ТАБЛИЦА РЕЗИСТОВ К УРОНУ:", col2_x, content_y + 42.0, 12.5, YELLOW);
    let rf = format!("• Физ. урон: {} | Огонь: {}", res_phys, res_fire);
    let rh = format!("• Лед/Холод: {} | Святой: {}", res_ice, res_holy);
    let rp = format!("• Яд/Кислота: {} | Чистый: 0%", res_poison);
    let xp_str = format!("• Награда Боссу: {} XP сфер", xp_drop);
    let champ_str = "• Шанс Чемпиона: 12% (+80% HP, +35% DMG)";

    fonts.draw_text(&rf, col2_x, content_y + 61.0, 11.5, LIGHTGRAY);
    fonts.draw_text(&rh, col2_x, content_y + 80.0, 11.5, LIGHTGRAY);
    fonts.draw_text(&rp, col2_x, content_y + 99.0, 11.5, LIGHTGRAY);
    fonts.draw_text(&xp_str, col2_x, content_y + 118.0, 11.5, ORANGE);
    fonts.draw_text(champ_str, col2_x, content_y + 137.0, 11.5, GOLD);

    // 2.2 Тактическое руководство и Лор (Wikipedia Style Lore & Strategy)
    let lore_box_y = content_y + stats_box_h + 12.0;
    let lore_box_h = modal_h - (lore_box_y - y) - 20.0;
    draw_rectangle(right_x, lore_box_y, right_w, lore_box_h, Color::new(0.08, 0.08, 0.12, 0.95));
    draw_rectangle_lines(right_x, lore_box_y, right_w, lore_box_h, 1.5, Color::new(0.4, 0.35, 0.5, 0.8));

    fonts.draw_heading("ТАКТИЧЕСКОЕ РУКОВОДСТВО И СИНЕРГИИ", right_x + 16.0, lore_box_y + 24.0, 14.0, GOLD);

    let (strat1, strat2, strat3, lore_l1, lore_l2) = match tier {
        1 => (
            "• ТАКТИКА: Идеальное пушечное мясо. Дешевые отряды сбивают наводку снарядов босса.",
            "• СИНЕРГИЯ [H]: Чумные Споры наделяют орду ядом при атаках и защищают Алтари.",
            "• КОНТРА: Слабы против Клинка Ветра и Огненной Ауры — погибают мгновенно.",
            "ЛОР: Бесчисленные скелеты, поднятые из праха падших армий нечестивым ритуалом.",
            "Они не ведают страха и усталости, подчиняясь лишь мысленной воле Режиссера Зла."
        ),
        2 => (
            "• ТАКТИКА: Сверхвысокая скорость (160 px/с). Заставляют босса непрерывно кайтить.",
            "• АНТИ-МЕДИТАЦИЯ: Ни за что не дадут боссу стоять 1.2 сек на месте для регенерации HP!",
            "• СИНЕРГИЯ [F]: Ярость Крови разгоняет их скорость до невообразимых 180+ px/с.",
            "ЛОР: Изголодавшиеся адские псы, чующие живую кровь за десятки лиг вокруг.",
            "Они всегда атакуют стаей, сжимая кольцо окружения и перекрывая пути отхода."
        ),
        3 => (
            "• ТАКТИКА: Дальнобойный обстрел (320 px). Вынуждают босса тратить Рывок (Dash).",
            "• ФОКУС БОССА: Босс запрограммирован считать стрелков высокоприоритетной целью!",
            "• РАЗМЕЩЕНИЕ: Призывайте вокруг алтаря, чтобы аура исцеления поддерживала их жизнь.",
            "ЛОР: Фанатики Инфернального культа. Плетут стрелы концентрированной скверны,",
            "которые прожигают освященную броню и наносят чистый магический урон."
        ),
        4 => (
            "• ТАКТИКА: Живая крепость с 380 HP и 14 брони. Неуязвимы к Ледяным Осколкам (100% иммунитет).",
            "• ПОГЛОЩЕНИЕ: Заслоняют собой стрелков и алтари от прямого урона Скипетра Арканы.",
            "• СИНЕРГИЯ [G]: Панцирь дает им дополнительную броню, превращая в непробиваемые монолиты.",
            "ЛОР: Колоссы из вечного льда, оскверненные древними рунами погибели.",
            "Их гранитные тела поглощают кинетическую мощь атак, прикрывая хрупких магов."
        ),
        5 => (
            "• ТАКТИКА: Стремительный рывок на 185 px/с и сокрушительный взрыв на 220 урона!",
            "• ИГНОР БРОНИ: Наносят чистый взрывной урон по площади (65 px), моментально сбривая HP босса.",
            "• ПАНИКА ИИ: Заставляют нейросеть босса экстренно спасаться бегством.",
            "ЛОР: Одержимые фанатики с бочками адского пороха за плечами.",
            "В их безумных глазах отражается лишь пламенная жажда самопожертвования во славу Бездны."
        ),
        6 => (
            "• ТАКТИКА: При получении урона телепортируются прямо за спину цели!",
            "• СРЫВ КАЙТИНГА: Лишают босса возможности безнаказанно расстреливать врагов на отходе.",
            "• СИНЕРГИЯ [F+G]: Под Яростью и Панцирем становятся смертоносными дуэлянтами.",
            "ЛОР: Элитные порождения мрака, соскальзывающие сквозь складки пространства.",
            "Их клинки смазаны ядом преисподней, лишающим жертву возможности сопротивляться."
        ),
        7 => (
            "• ТАКТИКА: Залповый огонь разрывными огненными шарами на 350 px. 100% иммунитет к огню!",
            "• АРТИЛЛЕРИЯ: Пока голем или скелеты отвлекают босса, элементали наносят чудовищный урон.",
            "• ПОДЖОГ: Оставляют горящие следы, наносящие периодический огненный урон.",
            "ЛОР: Воплощенная ярость первородного инфернального огня.",
            "Их присутствие раскаляет воздух добела, превращая доспехи паладинов в расплавленный металл."
        ),
        8 => (
            "• ТАКТИКА: Великий Жнец Смерти. 2800 HP, 24 брони и рассекающая круговая коса!",
            "• ЧИСТЫЙ УРОН: Удары косы наносят 95 чистого урона, полностью игнорируя броню босса.",
            "• ФИНАЛЬНЫЙ ШТУРМ: Выпускайте под прикрытием стрелков и алтарей для победного сжатия кольца.",
            "ЛОР: Один из Четырех Всадников Апокалипсиса, восстающий в решающий час.",
            "Его взмах срезает саму ткань жизни, не оставляя героям ни единого шанса на спасение."
        ),
        9 => (
            "• ТАКТИКА: Дред-Фаланга из 8 тяжеловооруженных скелетов с башенными щитами (120 HP, 6 брони).",
            "• СТОЙКОСТЬ: 100% иммунитет к любому отбрасыванию (Knockback Immune) — зажимают босса в клещи.",
            "• СИНЕРГИЯ [G]: Под Панцирем выдерживают концентрированный шквал клинков босса.",
            "ЛОР: Гвардейцы Древней Империи, замурованные в проклятые обсидиановые доспехи.",
            "Их железный строй не дрогнул при падении столицы и не дрогнет пред паладином."
        ),
        10 => (
            "• ТАКТИКА: Адские Церберы (скорость 180 px/с — на 56% быстрее босса!) с огненным наскоком.",
            "• АНТИ-КАЙТ: Мгновенно настигают босса даже при использовании рывка (Dash).",
            "• СИНЕРГИЯ [F]: Под Яростью скорость достигает 210+ px/с, превращая их в огненный смерч.",
            "ЛОР: Трехглавые гончие из самых глубин Тартара, вскормленные пеплом грешников.",
            "Их челюсти источают негасимое пламя, сжигающее даже священную плоть."
        ),
        11 => (
            "• ТАКТИКА: Архикультисты Бездны — элитные снайперы с дальностью поражения 380 пикселей!",
            "• ЧИСТЫЙ УРОН: Выстрелы сгустками чистой темной материи (48 урона) игнорируют броню.",
            "• ПРИОРИТЕТ: Держат предельную дистанцию, вынуждая босса постоянно маневрировать.",
            "ЛОР: Верховные жрецы Черного Солнца, отдавшие свои души в обмен на знание запретных заклятий.",
            "Каждое их слово разрывает ткань реальности, призывая губительную энтропию."
        ),
        12 => (
            "• ТАКТИКА: Обсидиановые Колоссы с 1450 HP и 30 плоской брони — живые крепости орды!",
            "• БЛОКАДА: Поглощают сотни снарядов босса, закрывая собой артиллерию и алтари.",
            "• ИММУНИТЕТ: Полный иммунитет к отбрасыванию и 80% резист к ледяным замедлениям.",
            "ЛОР: Древние титаны земли, сплавленные с остывающей лавой подземных вулканов.",
            "Их поступь сотрясает подземелья, а гранитные кулаки крушат любые преграды."
        ),
        13 => (
            "• ТАКТИКА: Проклятые Мучители — сверхбыстрые подрывники (205 px/с) с ядерным зарядом (550 чистый сплэш)!",
            "• ОДИН УДАР — МИНУС ПОЛОВИНА HP: Контактный подрыв взрывает четверть арены.",
            "• ЭКСТРЕННАЯ ТРЕВОГА: Нейросеть босса бросает все силы на бегство при их появлении.",
            "ЛОР: Нечестивые камикадзе, несущие в своих телах концентрированные ядра погибели.",
            "Они жаждут лишь мгновения ослепительной вспышки, уносящей за собой паладина."
        ),
        14 => (
            "• ТАКТИКА: Призрачные Ловчие с 1800 HP и фазовым сдвигом каждые 3 секунды прямо к боссу!",
            "• НЕУЛОВИМОСТЬ: Игнорируют препятствия и снаряды во время фазового скачка.",
            "• УДАР В СПИНУ: Наносят сокрушительные удары в спину (110 урона), сбивая прицел всех заклинаний.",
            "ЛОР: Высшие генералы легионов теней, повелевающие сумрачным измерением.",
            "Они скользят между мирами, настигая обреченную жертву в любом укрытии."
        ),
        15 => (
            "• ТАКТИКА: Солнечные Архонты — падшие серафимы с 2600 HP и 100% иммунитетом к огню!",
            "• АРТИЛЛЕРИЙСКИЙ ШКВАЛ: Запускают лучевые кометы на 440 px, нанося 140 урона по площади.",
            "• ОГНЕННЫЙ АД: Превращают арену в пылающее море, сжигая все вокруг.",
            "ЛОР: Некогда светлые ангелы, совращенные шепотом бездны и обратившие свой свет в испепеляющий огонь.",
            "Их гнев не знает пощады, а священные крылья объяты адским пламенем."
        ),
        _ => (
            "• ТАКТИКА: АВАТАР ЗАБВЕНИЯ — Верховный владыка Бездны! 11900 HP, 45 брони и волны чистого урона (280)!",
            "• КОЛОССАЛЬНАЯ МОЩЬ: Рассекающие удары на 500 px пробивают любую защиту паладина.",
            "• АБСОЛЮТНЫЙ ТИТАН: Несгибаемый владыка орды, сокрушающий босса в финальной битве.",
            "ЛОР: Древнейшее первородное божество энтропии, восстающее из небытия раз в тысячелетие.",
            "Его приход знаменует неизбежный конец эпохи и погружение мира в вечную тьму."
        ),
    };

    let text_max_w = right_w - 32.0;
    let mut cur_y = lore_box_y + 46.0;
    cur_y = fonts.draw_text_wrapped(strat1, right_x + 16.0, cur_y, 11.5, 16.0, text_max_w, WHITE) + 4.0;
    cur_y = fonts.draw_text_wrapped(strat2, right_x + 16.0, cur_y, 11.5, 16.0, text_max_w, SKYBLUE) + 4.0;
    cur_y = fonts.draw_text_wrapped(strat3, right_x + 16.0, cur_y, 11.5, 16.0, text_max_w, YELLOW) + 4.0;

    draw_line(right_x + 16.0, cur_y + 4.0, right_x + right_w - 16.0, cur_y + 4.0, 1.0, DARKGRAY);
    cur_y += 20.0;

    fonts.draw_heading("ЭНЦИКЛОПЕДИЧЕСКАЯ СПРАВКА (WIKI LORE):", right_x + 16.0, cur_y, 12.0, GOLD);
    cur_y += 18.0;

    let full_lore = format!("{} {}", lore_l1, lore_l2);
    fonts.draw_text_wrapped(&full_lore, right_x + 16.0, cur_y, 11.5, 16.0, text_max_w, LIGHTGRAY);

    let tip_text = "Совет: Нажмите клавишу [Esc] или кнопку закрытия в углу, чтобы вернуться в бой";
    fonts.draw_text(tip_text, right_x + 16.0, lore_box_y + lore_box_h - 14.0, 11.0, GRAY);

    DossierResult {
        close_requested,
        summon_requested,
    }
}
