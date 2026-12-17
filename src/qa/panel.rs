//! Draw and hit-test the same geometry. No controls pass through to the world.
use super::*;
use crate::content::{
    passives::{ALL_PASSIVES, get_passive_def},
    weapons::{EVOLUTION_RECIPES, get_weapon_def},
};
use crate::ecs::components::inventory::PerkChoice;
use Op::*;
use lab::*;
const PAPER: Color = color_u8!(245, 230, 200, 255);
const AMBER: Color = color_u8!(247, 188, 102, 255);
const MINT: Color = color_u8!(133, 219, 193, 255);
const INK: Color = color_u8!(23, 20, 30, 255);
const FINE: Color = color_u8!(177, 166, 170, 255);
const REDDISH: Color = color_u8!(255, 136, 118, 255);
const GRAPE: Color = color_u8!(51, 41, 57, 255);
const PLUM: Color = color_u8!(99, 57, 68, 255);
const TABS: [&str; 8] = [
    "Сцена",
    "Орда",
    "Ресурсы",
    "Стройки",
    "Боссы",
    "Умения",
    "Эффекты",
    "Журнал",
];

pub(super) fn scale() -> f32 {
    (screen_width() / 1300.)
        .min(screen_height() / 720.)
        .clamp(0.001, 1.4)
}
pub(super) fn width() -> f32 {
    430. * scale()
}
pub(super) fn layout(size: Vec2, hidden: bool) -> Rect {
    let size = size.max(Vec2::ONE);
    let side = if hidden {
        0.
    } else {
        430. * (size.x / 1300.).min(size.y / 720.).clamp(0.001, 1.4)
    };
    let h = 52.
        * ((size.x - side) / 940.)
            .min(size.y / 640.)
            .clamp(0.001, 1.32);
    Rect::new(side, h, (size.x - side).max(1.), (size.y - h).max(1.))
}
#[derive(Default)]
pub(super) struct Tray {
    pub tab: usize,
    pub hidden: bool,
    pub sound: usize,
    pub drawn_size: Vec2,
    pub buttons: Vec<(Op, Rect)>,
}
struct Painter<'a> {
    f: &'a GameFonts,
    s: f32,
    y: f32,
    mouse: Vec2,
    buttons: &'a mut Vec<(Op, Rect)>,
}
impl Painter<'_> {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        draw_rectangle(x * self.s, y * self.s, w * self.s, h * self.s, c);
    }
    fn text(&self, t: &str, x: f32, y: f32, size: f32, col: Color, max: f32) {
        let mut pt = size * self.s;
        let width = self.f.measure_text(t, pt).width;
        if width > max * self.s {
            pt *= max * self.s / width;
        }
        self.f.draw_text(t, x * self.s, y * self.s, pt, col);
    }
    fn section(&mut self, txt: impl AsRef<str>) {
        self.text(txt.as_ref(), 18., self.y + 17., 15.5, AMBER, 396.);
        self.y += 26.;
    }
    fn info(&mut self, txt: impl AsRef<str>) {
        self.line(txt.as_ref(), FINE);
    }
    fn line(&mut self, t: &str, color: Color) {
        self.text(t, 18., self.y + 16., 15.5, color, 395.);
        self.y += 23.;
    }
    fn btn(&mut self, x: f32, y: f32, w: f32, h: f32, t: &str, op: Op, selected: bool) {
        let r = Rect::new(x * self.s, y * self.s, w * self.s, h * self.s);
        let hover = r.contains(self.mouse);
        let (fill, ink) = if selected {
            (AMBER, INK)
        } else if hover {
            (PLUM, PAPER)
        } else {
            (GRAPE, PAPER)
        };
        draw_rectangle(r.x, r.y, r.w, r.h, fill);
        if hover {
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.7 * self.s, AMBER);
        }
        let mut pt = 16. * self.s;
        let dim = self.f.measure_text(t, pt);
        pt *= ((r.w - 12. * self.s) / dim.width.max(1.)).min(1.);
        let dim = self.f.measure_text(t, pt);
        self.f.draw_text(
            t,
            r.x + (r.w - dim.width) * 0.5,
            r.y + r.h * 0.5 + pt * 0.33,
            pt,
            ink,
        );
        self.buttons.push((op, r));
    }
    fn row(&mut self, v: &[(&str, Op)], active: Option<Op>) {
        let step = 400. / v.len() as f32;
        for (i, (t, op)) in v.iter().enumerate() {
            self.btn(
                17. + i as f32 * step,
                self.y,
                step - 4.,
                30.,
                t,
                *op,
                active == Some(*op),
            );
        }
        self.y += 35.;
    }
    fn pair(&mut self, t: &str, down: Op, up: Op) {
        self.btn(17., self.y, 44., 30., "−", down, false);
        self.text(t, 77., self.y + 21., 17., PAPER, 277.);
        self.btn(369., self.y, 44., 30., "+", up, false);
        self.y += 35.;
    }
}
fn choice_name(p: &PerkChoice) -> String {
    match p {
        PerkChoice::UpgradeWeapon(k) => get_weapon_def(*k).name.into(),
        PerkChoice::UpgradePassive(k) => get_passive_def(*k).name.into(),
        PerkChoice::EvolveWeapon { to, .. } => format!("Эволюция: {}", get_weapon_def(*to).name),
        PerkChoice::LimitBreakDamage { name, .. } => format!("Урон: {name}"),
        PerkChoice::LimitBreakCooldown { name, .. } => format!("Откат: {name}"),
        PerkChoice::LimitBreakProjectiles { name, .. } => format!("Снаряды: {name}"),
        PerkChoice::LimitBreakTitanVigor => "Жизнь титана".into(),
        PerkChoice::LimitBreakAdaptiveArmor => "Адаптивная броня".into(),
        PerkChoice::LimitBreakPredatorSpeed => "Скорость хищника".into(),
    }
}
impl Tray {
    pub fn area(&self) -> Rect {
        layout(vec2(screen_width(), screen_height()), self.hidden)
    }
    pub fn draw(
        &mut self,
        f: &GameFonts,
        l: &Lab,
        pack: u8,
        muted: bool,
        pointer: Vec2,
        placing: Option<u8>,
    ) {
        let area = self.area();
        self.drawn_size = vec2(screen_width(), screen_height());
        let w = &l.world;
        let boss = w.bosses.row(l.target);
        let inv = boss.boss_inventory;
        let d = w.directors.row(0);
        let cfg = get_squad_config(l.tier);
        self.buttons.clear();
        let s = scale();
        let mut p = Painter {
            f,
            s,
            y: 64.,
            mouse: pointer,
            buttons: &mut self.buttons,
        };

        let vh = screen_height() / s;

        if !self.hidden {
            p.rect(0., 0., 430., vh, INK);
            p.rect(428., 0., 2., vh, PLUM);
            p.rect(17., 16., 4., 34., AMBER);
            p.text("КУЛИСЫ", 33., 36., 25., PAPER, 210.);
            p.text("ANTI_VS    /    ЛОКАЛЬНЫЙ СТЕНД", 33., 53., 12., FINE, 265.);
            p.text("F2   Вкладки", 302., 39., 17., AMBER, 110.);
            for (i, t) in TABS.iter().enumerate() {
                p.btn(
                    17. + (i % 4) as f32 * 100.,
                    64. + (i / 4) as f32 * 34.,
                    96.,
                    30.,
                    t,
                    Tab(i),
                    i == self.tab,
                );
            }
            p.y = 143.;
            p.row(&[("+1 секунда", Step(20)), ("F5   Сброс", Reset)], None);
            p.rect(17., 184., 396., 1., GRAPE);
            p.y = 193.;
            match self.tab {
                0 => {
                    p.section("01   /   ПОСТАНОВКА  ·  новая попытка с паузы");
                    for (i, slides) in SCENES.chunks(3).enumerate() {
                        let entries = slides
                            .iter()
                            .enumerate()
                            .map(|(j, &s)| (s, Scene(i * 3 + j)))
                            .collect::<Vec<_>>();
                        p.row(&entries, Some(Scene(l.scene)));
                    }
                    p.pair(
                        &format!("Seed   {}   ·   меняет сцену сразу", l.seed),
                        Seed(-1),
                        Seed(1),
                    );
                    p.section("02   /   УПРАВЛЕНИЕ");
                    p.row(
                        &[(
                            if l.director_bot {
                                "ИИ Режиссёра: да"
                            } else {
                                "ИИ Режиссёра: нет   /   для роли босса"
                            },
                            Bot,
                        )],
                        l.director_bot.then_some(Bot),
                    );
                    p.info("Босс №1: WASD, Shift. Режиссёр: босс под ИИ.");
                    p.info("Стрелки двигают камеру. Колесо меняет масштаб.");
                    p.info("С панелью: Alt+ЛКМ метка, Alt+ПКМ QA-группа.");
                    p.section("03   /   КАМЕРА");
                    p.row(
                        &[
                            ("К цели", Track),
                            ("К метке", Camera),
                            ("−", Zoom(-1)),
                            ("+", Zoom(1)),
                        ],
                        None,
                    );
                    p.info("У стены и у края: держи D, следи за снарядами.");
                    p.row(
                        &[(
                            &format!(
                                "Лимит матча: {:.0} с   /   смена в тике 0",
                                w.match_rules.cap_seconds()
                            ),
                            Cap,
                        )],
                        None,
                    );
                }
                1 => {
                    p.section(format!("T{:02}   /   {}", l.tier, cfg.name));
                    for row in 0..3 {
                        let labels = (1 + 6 * row..=6 + 6 * row)
                            .map(|i| format!("{i:02}"))
                            .collect::<Vec<_>>();
                        let v = labels
                            .iter()
                            .enumerate()
                            .map(|(i, s)| (s.as_str(), Tier(1 + 6 * row + i as u8)))
                            .collect::<Vec<_>>();
                        p.row(&v, Some(Tier(l.tier)));
                    }
                    p.pair(
                        &format!("Количество   /   {}", AMOUNTS[l.count]),
                        Count(-1),
                        Count(1),
                    );
                    p.pair(
                        &format!("Радиус   /   {} px", RADII[l.radius]),
                        Radius(-1),
                        Radius(1),
                    );
                    p.row(
                        &[
                            (
                                ["Диск на метке", "Кольцо цели", "Линия у цели"][l.layout],
                                Layout,
                            ),
                            (
                                if l.elite {
                                    "Элита T01–16"
                                } else {
                                    "Обычный шанс"
                                },
                                Elite,
                            ),
                        ],
                        l.elite.then_some(Elite),
                    );
                    p.row(
                        &[
                            ("QA: создать", Spawn),
                            (
                                &if l.wave == 0 {
                                    "Повтор: нет".into()
                                } else {
                                    format!("Через {} с", WAVES[l.wave] / 20)
                                },
                                Wave,
                            ),
                            ("Очистить", Purge),
                        ],
                        Some(Spawn),
                    );
                    p.section("ПО ПРАВИЛАМ  /  на периметре");
                    p.info(format!(
                        "Отряд ×{} за {:.0}  ·  траты {:.0} / {:.0}",
                        cfg.count, cfg.cost, d.total_points_spent, cfg.unlock_spent_threshold
                    ));
                    p.row(
                        &[("Купить отряд", Squad(false)), ("На все души", Squad(true))],
                        None,
                    );
                    p.info("T17–18: до 8 за раз в QA, по игре один герой.");
                    p.row(
                        &[("Инспектор: моб у метки", Inspect)],
                        l.inspect.then_some(Inspect),
                    );
                }
                2 => {
                    p.section("ЭКОНОМИКА   /   параметры QA");
                    p.pair(
                        &format!("Души   {:.0}    /    шаг 1000", d.points),
                        Souls(-1000),
                        Souls(1000),
                    );
                    p.pair(
                        &format!("Доход   {:.1}    /    шаг 10", d.income_rate),
                        Income(-10),
                        Income(10),
                    );
                    p.info(format!(
                        "Потрачено {:.0}   /   призвано {}",
                        d.total_points_spent, d.total_mobs_spawned
                    ));
                    p.row(
                        &[("Порог всех тиров", Unlock), ("Снять откаты", Refresh)],
                        None,
                    );
                    p.section("УЛУЧШЕНИЯ   /   за души");
                    for (i, (name, level)) in [
                        ("Ярость", d.grade_fury),
                        ("Панцирь", d.grade_carapace),
                        ("Споры", d.grade_pestilence),
                    ]
                    .iter()
                    .enumerate()
                    {
                        p.row(
                            &[
                                (&format!("{name}  {level}   +1"), Grade(i as u8, false)),
                                ("На все", Grade(i as u8, true)),
                            ],
                            None,
                        );
                    }
                    p.section(format!("T{:02}   /   {}", l.tier, cfg.name));
                    p.info(format!(
                        "Цена {:.0}   /   герой: откат {:.1} с",
                        cfg.cost, d.hero_cooldown
                    ));
                    p.row(
                        &[("Купить отряд", Squad(false)), ("Выбрать тир", Tab(1))],
                        None,
                    );
                    p.info("Порог тира не выдаёт души и не снимает откат.");
                }
                3 => {
                    let tier = l.tier.min(16);
                    p.section("СТРОЙКИ   /   Alt+ЛКМ: место на карте");
                    p.row(&[(&format!("T{:02}   {}", l.tier, cfg.name), Tab(1))], None);
                    p.info(if l.tier > 16 {
                        "Только стена: для героев нет алтаря".into()
                    } else {
                        format!(
                            "Алтарь: {:.0} душ, откат {:.1} с",
                            altar_cost(tier),
                            d.altar_cooldown_for_tier(tier)
                        )
                    });
                    p.row(
                        &[
                            ("Купить алтарь", Build(false, true)),
                            ("Купить стену", Build(true, true)),
                        ],
                        None,
                    );
                    p.row(
                        &[
                            ("QA: алтарь", Build(false, false)),
                            ("QA: стена", Build(true, false)),
                            ("Ряд стен", Row),
                        ],
                        None,
                    );
                    p.row(
                        &[("Импульс алтарей", Fountain), ("Снять откаты", Refresh)],
                        None,
                    );
                    p.row(
                        &[
                            ("Убрать у метки", Remove),
                            ("Убрать постройки", ClearStructures),
                        ],
                        None,
                    );
                    p.section("ОБЕЛИСК   /   игровой цикл");
                    let ob = w.structures.iter().find(|s| {
                        s.structure_type == crate::content::structures::STRUCTURE_OBELISK
                            && s.is_active
                    });
                    p.info(ob.map_or_else(
                        || {
                            format!(
                                "До активации {:.1} с · живой герой блокирует",
                                w.obelisk_cycle_timer
                            )
                        },
                        |o| {
                            format!(
                                "Заряд {:.1} с   /   HP {:.0}",
                                o.state_timer, o.health.current
                            )
                        },
                    ));
                    p.row(
                        &[
                            ("Активировать", Cycle),
                            ("Показать", Locate),
                            ("Прорыв", Breach),
                        ],
                        None,
                    );
                    p.info("Импульс, активация, прорыв: нажми N для тика.");
                    p.info("QA обходит цену, но не проверку места.");
                    p.row(&[("Камера к боссу", Track), ("Цель к метке", Move)], None);
                }
                4 => {
                    p.section(format!(
                        "БОСС №{}   /   HP {:.0} из {:.0}   /   броня {:.0}",
                        boss.id,
                        boss.boss_health.current,
                        boss.boss_health.max,
                        boss.boss_resistances.flat_armor
                    ));
                    p.row(
                        &[
                            ("Смена цели", Target),
                            ("Союзник +1", AddBoss),
                            ("Камера", Track),
                        ],
                        None,
                    );
                    p.row(
                        &[("Телепорт", Move), ("К краю", Edge), ("Рывок №1", Dash)],
                        None,
                    );
                    p.row(
                        &[
                            ("HP 1", FloorHp),
                            ("Лечение", Heal),
                            ("Броня −5", Armor(-5)),
                            ("Броня +5", Armor(5)),
                        ],
                        None,
                    );
                    p.info(format!(
                        "Защита {:.1} с   /   яд {:.1} с   /   рывок {:.1} с",
                        boss.boss_invulnerable_timer,
                        boss.boss_poison_timer,
                        boss.boss_dash_cooldown
                    ));
                    p.row(
                        &[
                            ("Защита 10 с", Guard),
                            ("Яд 5 с", Poison),
                            ("Снять оба", Cure),
                        ],
                        None,
                    );
                    p.section("КОНТАКТНЫЙ СНАРЯД   /   расчёт на тике");
                    p.pair(
                        &format!("Урон до защиты   {:.0}", HITS[l.force]),
                        Force(-1),
                        Force(1),
                    );
                    p.row(
                        &[
                            (TYPES[l.kind], Kind),
                            ("В босса", Shot(true)),
                            ("В моба", Shot(false)),
                        ],
                        Some(Shot(true)),
                    );
                    p.row(
                        &[
                            (
                                &format!(
                                    "Барьер: {}  →  {}",
                                    inv.astral_cloak_charges,
                                    if inv.astral_cloak_charges == 0 { 3 } else { 0 }
                                ),
                                Barrier,
                            ),
                            ("Метка на цель", MarkCenter),
                        ],
                        None,
                    );
                    p.info("Сними барьер → В босса → N. Моб: у метки.");
                    p.info(format!(
                        "Итого по боссам: {:.0}  /  рывок и ход: только №1",
                        w.total_damage_dealt_to_boss
                    ));
                    p.row(
                        &[("Откаты в ноль", Refresh), ("Уровни и перки", Tab(5))],
                        None,
                    );
                    p.row(
                        &[
                            ("HP +160", Attribute(0)),
                            ("Адаптация", Attribute(1)),
                            ("Скорость +8%", Attribute(2)),
                        ],
                        None,
                    );
                }
                5 => {
                    let recipe = &EVOLUTION_RECIPES[l.weapon];
                    let pass = ALL_PASSIVES[l.passive];
                    let slot = inv
                        .get_weapon(recipe.base)
                        .or_else(|| inv.get_weapon(recipe.evolved));
                    p.section(format!(
                        "БОСС №{}  /  ур. {}   /   XP {:.0} из {:.0}   /   слоты {} + {}",
                        boss.id,
                        inv.level,
                        inv.current_xp,
                        inv.xp_to_next_level,
                        inv.weapons.len(),
                        inv.passives.len()
                    ));
                    p.pair(
                        &format!(
                            "{:02}   {} · {}",
                            l.weapon + 1,
                            get_weapon_def(slot.map_or(recipe.base, |v| v.kind)).name,
                            slot.map_or(0, |v| v.level)
                        ),
                        Weapon(-1),
                        Weapon(1),
                    );
                    p.row(
                        &[
                            ("Навык +1", Upgrade),
                            ("К паре", Partner),
                            ("Эволюция", Evolve),
                        ],
                        None,
                    );
                    p.info(format!(
                        "Ур. 8 + {}   →   {}",
                        get_passive_def(recipe.passive).name,
                        get_weapon_def(recipe.evolved).name
                    ));
                    p.pair(
                        &format!(
                            "{:02}   {} · {}",
                            l.passive + 1,
                            get_passive_def(pass).name,
                            inv.get_passive_level(pass)
                        ),
                        Passive(-1),
                        Passive(1),
                    );
                    p.row(&[("Пассивка +1", Learn), ("Сменить цель", Target)], None);
                    p.section("ЗА ПРЕДЕЛОМ   /   принудительно, для навыка");
                    p.row(
                        &[
                            ("Урон", LimitBreak(0)),
                            ("Откат", LimitBreak(1)),
                            ("Снаряд", LimitBreak(2)),
                        ],
                        None,
                    );
                    p.row(&[("До уровня", Level), ("Реликвия", Relic)], None);
                    if let Some(opts) = boss.level_up_options {
                        for (i, choice) in opts.iter().enumerate() {
                            p.row(
                                &[(&format!("{}   /   {}", i + 1, choice_name(choice)), Pick(i))],
                                None,
                            );
                        }
                    } else {
                        p.info("ИИ выбирает сам. За босса появятся варианты.");
                        p.info("К паре: выбирает нужную пассивку, не выдаёт её.");
                        p.info("Сброс очищает сборку полностью.");
                    }
                }

                6 => {
                    p.section(format!(
                        "СТАТУСЫ 5 С   /   все T{:02} · {}",
                        l.tier, cfg.name
                    ));
                    p.row(
                        &[
                            ("Огонь", Status(0)),
                            ("Яд", Status(1)),
                            ("Медленно", Status(2)),
                            ("Лёд", Status(3)),
                            ("Снять", Status(4)),
                        ],
                        None,
                    );
                    p.row(
                        &[
                            ("Кристалл", Drop(false)),
                            ("Магнит", Drop(true)),
                            ("Очистить FX", ClearFx),
                        ],
                        None,
                    );
                    p.info("Очистка убирает и зоны, снаряды, дроп.");
                    p.section("СЦЕНА И ЗВУК   /   музыка выключена");
                    p.row(
                        &[
                            (&format!("Мобы v{pack} · сменить"), Skin),
                            (
                                if muted {
                                    "Включить SFX"
                                } else {
                                    "Выключить SFX"
                                },
                                ToggleSfx,
                            ),
                        ],
                        None,
                    );
                    p.pair(
                        &format!("{:02}   /   {:?}", self.sound + 1, SOUNDS[self.sound]),
                        Sound(-1),
                        Sound(1),
                    );
                    p.row(&[("Прослушать", Play), ("Метка на цели", MarkCenter)], None);
                    p.section("ИЗМЕРЕНИЯ   /   медиана и p95, мс");
                    let (a, b) = Probe::quantiles(&l.probe.frames);
                    let (c, d) = Probe::quantiles(&l.probe.ticks);
                    p.info(format!(
                        "Интервал кадров · {}   /   {a:.2}   /   {b:.2}",
                        l.probe.frames.len()
                    ));
                    p.info(format!(
                        "Симуляция · {}   /   {c:.3}   /   {d:.3}",
                        l.probe.ticks.len()
                    ));
                    p.row(
                        &[("Новая выборка", Readout), ("Рой · 1000", Scene(5))],
                        None,
                    );
                    p.info("Окно до 240 отсчётов. Интервал включает VSync.");
                }
                _ => {
                    p.section(format!(
                        "ДЕЙСТВИЯ   /   {} записей   /   номер тика",
                        l.log.len()
                    ));
                    for (good, entry) in l.log.iter().skip(l.scroll).take(14) {
                        p.line(entry, if *good { PAPER } else { REDDISH });
                    }
                    p.y = 556.;
                    p.row(&[("Новее", Log(-12)), ("Старее", Log(12))], None);
                    p.info("В памяти до 160 записей. Esc завершает сессию.");
                }
            }
            debug_assert!(p.y <= 645., "Panel overflow: {} {}", self.tab, p.y);
            p.rect(17., vh - 75., 396., 1., PLUM);
            if l.inspect {
                let near = w
                    .mobs
                    .iter()
                    .filter(|m| m.health.is_alive())
                    .min_by(|a, b| {
                        a.pos
                            .distance_squared(l.mark)
                            .total_cmp(&b.pos.distance_squared(l.mark))
                    });
                if let Some(m) = near {
                    let e = m.status;
                    p.text(
                        &format!(
                            "#{}  T{:02}  {}  {}",
                            m.id,
                            m.tier,
                            get_squad_config(m.tier).name,
                            if m.is_elite { "ЭЛИТА" } else { "" }
                        ),
                        17.,
                        vh - 55.,
                        15.,
                        AMBER,
                        396.,
                    );
                    p.text(
                        &format!(
                            "HP {:.1}/{:.0}  Урон {:.1}  Скор. {:.1}  Атак {}",
                            m.health.current,
                            m.health.max,
                            m.damage,
                            m.vel.length(),
                            m.attack_count
                        ),
                        17.,
                        vh - 34.,
                        14.5,
                        PAPER,
                        396.,
                    );
                    p.text(
                        &format!(
                            "Огонь {:.1}  Яд {:.1}  Холод {:.1}  Лёд {:.1} с",
                            e.burn_timer, e.poison_timer, e.slow_timer, e.freeze_timer
                        ),
                        17.,
                        vh - 13.,
                        14.5,
                        MINT,
                        396.,
                    );
                } else {
                    p.text("Инспектор: нет живых мобов", 17., vh - 30., 16., FINE, 396.);
                }
            } else {
                p.text(
                    "Alt+ЛКМ  Метка    /    Alt+ПКМ  QA-группа",
                    17.,
                    vh - 46.,
                    16.,
                    MINT,
                    396.,
                );
                p.text(
                    "F2   Вкладка       T   К цели       Esc   Выход",
                    17.,
                    vh - 20.,
                    15.,
                    FINE,
                    396.,
                );
            }
        }
        // Fixed five-control strip. Its own band stays outside the actual HUD.
        p.s = area.y / 52.;
        let x = area.x / p.s;
        let vw = area.w / p.s;
        p.rect(x, 0., vw, 52., INK);
        p.rect(x, 50., vw, 2., PLUM);
        p.btn(
            x + 10.,
            8.,
            132.,
            34.,
            if self.hidden {
                "F1   Кулисы +"
            } else {
                "F1   Свернуть"
            },
            Panel,
            false,
        );
        p.btn(
            x + 148.,
            8.,
            150.,
            34.,
            if l.player() {
                "Роль: Босс"
            } else {
                "Роль: Режиссёр"
            },
            Role,
            false,
        );
        p.btn(
            x + 304.,
            8.,
            96.,
            34.,
            if l.paused { "Старт" } else { "Пауза" },
            Pause,
            l.paused,
        );
        p.btn(x + 406., 8., 86., 34., "N  +1 тик", Step(1), false);
        p.btn(
            x + 498.,
            8.,
            63.,
            34.,
            &format!("×{}", SPEEDS[l.rate]),
            Speed,
            false,
        );
        let flag = if tick::match_finished(w) {
            "ФИНИШ"
        } else if l.paused {
            "ПАУЗА"
        } else {
            "ИГРА"
        };
        let title = if let Some(t) = placing {
            if t == 0 {
                "СТЕНА  /  ЛКМ поставить  ·  ПКМ отменить".into()
            } else {
                format!("АЛТАРЬ T{t:02}  /  ЛКМ поставить  ·  ПКМ отменить")
            }
        } else if l.player() {
            format!(
                "{flag}   /   HP {:.1}/{:.0}  ·  цель №{}  ·  тик {}  ·  {} моб.",
                boss.boss_health.current,
                boss.boss_health.max,
                boss.id,
                w.simulation_tick,
                w.mobs.len()
            )
        } else {
            format!(
                "{flag}   /   тик {}   ·   мобов {}   ·   зум {:.1}×   ·   {} FPS",
                w.simulation_tick,
                w.mobs.len(),
                l.zoom,
                get_fps()
            )
        };
        p.text(
            &title,
            x + 578.,
            21.,
            15.,
            if placing.is_some() { AMBER } else { PAPER },
            vw - 590.,
        );
        if let Some((good, msg)) = l.log.front() {
            p.text(
                msg,
                x + 578.,
                41.,
                14.,
                if *good { MINT } else { REDDISH },
                vw - 590.,
            );
        }
    }
}
