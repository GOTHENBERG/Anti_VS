//! Offline experiment state. No driver, profiles, file-backed policies or saves.
//! Scene setup mutates only this World; real gameplay goes through authority/tick.
use super::*;
use crate::content::{
    mobs::spawn_single_mob_at_pos_with_elite,
    passives::ALL_PASSIVES,
    structures::{self as st, STRUCTURE_OBELISK},
    weapons::EVOLUTION_RECIPES,
};
use crate::ecs::{
    components::{
        combat::{DamageType, Faction, StatusEffects},
        inventory::*,
    },
    systems::boss_ai,
    world::{MAX_BOSSES, ProjectileEntity, SoulGemEntity},
};
use crate::render::sprites::WalkCycles;
use crate::window_presentation::PresentationState;
use std::collections::VecDeque;
use std::time::Instant;

pub(super) const AMOUNTS: [usize; 10] = [1, 3, 8, 18, 32, 100, 250, 500, 1000, 5000];
pub(super) const RADII: [f32; 6] = [0., 60., 120., 220., 420., 820.];
pub(super) const HITS: [f32; 7] = [1., 10., 25., 50., 100., 250., 10000.];
pub(super) const DAMAGE: [DamageType; 6] = [
    DamageType::Physical,
    DamageType::Fire,
    DamageType::Ice,
    DamageType::Poison,
    DamageType::Holy,
    DamageType::True,
];
pub(super) const TYPES: [&str; 6] = ["Физический", "Огонь", "Лёд", "Яд", "Святой", "Чистый"];
pub(super) const SPEEDS: [f32; 6] = [0.1, 0.25, 0.5, 1., 2., 4.];
pub(super) const SCENES: [&str; 7] = [
    "Базовая",
    "У стены",
    "У края",
    "Все типы",
    "Реанимация",
    "Рой · 1000",
    "Алтари",
];
pub(super) const WAVES: [u32; 5] = [0, 20, 60, 100, 200];
pub(super) const LIMIT: usize = 20000;
pub(super) const CENTER: Vec2 = Vec2::new(MAP_WIDTH * 0.5, MAP_HEIGHT * 0.5);

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(super) enum Op {
    Inspect,
    Cap,
    Attribute(u8),
    Tab(usize),
    Pause,
    Step(u32),
    Reset,
    Seed(i32),
    Speed,
    Scene(usize),
    Role,
    Bot,
    Dash,
    Tier(u8),
    Count(i32),
    Radius(i32),
    Layout,
    Elite,
    Wave,
    Spawn,
    Squad(bool),
    Purge,
    AddBoss,
    Target,
    Heal,
    FloorHp,
    Armor(i32),
    Guard,
    Barrier,
    Poison,
    Cure,
    Refresh,
    Move,
    Edge,
    Shot(bool),
    Force(i32),
    Kind,
    Status(usize),
    ClearFx,
    Drop(bool),
    Readout,
    Souls(i32),
    Income(i32),
    Unlock,
    Grade(u8, bool),
    Build(bool, bool),
    Row,
    Remove,
    Cycle,
    Breach,
    Fountain,
    Locate,
    ClearStructures,
    Level,
    Relic,
    Pick(usize),
    Weapon(i32),
    Passive(i32),
    Upgrade,
    Learn,
    Evolve,
    LimitBreak(u8),
    Partner,
    ToggleSfx,
    Sound(i32),
    Play,
    Skin,
    Camera,
    Zoom(i32),
    Log(i32),
    Panel,
    MarkCenter,
    Track,
}
pub(super) type Response = Result<String, &'static str>;
fn ok(s: impl Into<String>) -> Response {
    Ok(s.into())
}
fn insist(cond: bool, why: &'static str) -> Result<(), &'static str> {
    if cond { Ok(()) } else { Err(why) }
}
pub(super) fn shift(idx: &mut usize, by: i32, n: usize) {
    *idx = (*idx as i32 + by).rem_euclid(n as i32) as usize;
}
#[derive(Default)]
pub(super) struct Probe {
    pub ticks: VecDeque<f32>,
    pub frames: VecDeque<f32>,
}
impl Probe {
    pub fn push(q: &mut VecDeque<f32>, v: f32) {
        if q.len() == 240 {
            q.pop_front();
        }
        q.push_back(v);
    }
    pub fn quantiles(q: &VecDeque<f32>) -> (f32, f32) {
        if q.is_empty() {
            return (0., 0.);
        }
        let mut sorted = q.iter().copied().collect::<Vec<_>>();
        sorted.sort_unstable_by(f32::total_cmp);
        (
            sorted[sorted.len() / 2],
            sorted[(95 * sorted.len()).div_ceil(100) - 1],
        )
    }
}
pub(super) struct Lab {
    pub world: World,
    pub fx: PresentationState,
    pub walks: WalkCycles,
    pub seed: u32,
    pub scene: usize,
    pub paused: bool,
    pub rate: usize,
    pub clock: FrameTickAccumulator,
    pub pending_dash: bool,
    pub director_bot: bool,
    policy: ai::models::DirectorModel,
    pub tier: u8,
    pub count: usize,
    pub radius: usize,
    pub layout: usize,
    pub elite: bool,
    pub wave: usize,
    pub next_wave: u32,
    pub target: usize,
    pub kind: usize,
    pub force: usize,
    pub weapon: usize,
    pub passive: usize,
    pub inspect: bool,
    pub mark: Vec2,
    pub cam: Vec2,
    pub follow: bool,
    pub zoom: f32,
    pub log: VecDeque<(bool, String)>,
    pub scroll: usize,
    pub probe: Probe,
}
impl Lab {
    pub fn new() -> Self {
        let mut lab = Self {
            world: World::seeded(42, false),
            fx: PresentationState::interactive(),
            walks: Default::default(),
            seed: 42,
            scene: 0,
            paused: true,
            rate: 3,
            clock: Default::default(),
            pending_dash: false,
            director_bot: false,
            policy: Default::default(),
            tier: 3,
            count: 2,
            radius: 3,
            layout: 0,
            elite: false,
            wave: 0,
            next_wave: 0,
            target: 0,
            kind: 0,
            force: 3,
            weapon: 0,
            passive: 0,
            inspect: false,
            mark: CENTER + Vec2::X * 180.,
            cam: CENTER,
            follow: true,
            zoom: 1.,
            log: Default::default(),
            scroll: 0,
            probe: Default::default(),
        };
        lab.reset(0);
        lab.note(true, "Пауза · Пробел: старт. F1: инструменты.");
        lab
    }
    pub fn note(&mut self, good: bool, msg: &str) {
        if self.log.len() == 160 {
            self.log.pop_back();
        }
        self.log
            .push_front((good, format!("{:05}   {}", self.world.simulation_tick, msg)));
        self.scroll = 0;
    }
    pub fn tracked(&self) -> Vec2 {
        self.world.bosses.boss_pos[self.target]
    }
    pub fn player(&self) -> bool {
        self.world.bosses.human_controlled[0]
    }
    fn reset(&mut self, scene: usize) {
        self.scene = scene;
        self.world = World::seeded(self.seed.into(), false);
        self.fx = PresentationState::interactive();
        self.walks = Default::default();
        self.paused = true;
        self.rate = 3;
        self.clock.reset();
        self.pending_dash = false;
        self.director_bot = false;
        self.inspect = false;
        self.wave = 0;
        self.next_wave = 0;
        self.target = 0;
        self.follow = true;
        self.zoom = 1.;
        self.probe = Default::default();
        // Reproducible presets do not inherit the previous target, layout or role.
        let w = &mut self.world;
        w.bosses.human_controlled[0] = true;
        w.run_authoritative(|w| {
            spawn_corner_obelisks(w);
            match scene {
                1 | 2 => {
                    let p = if scene == 1 {
                        CENTER
                    } else {
                        vec2(MAP_WIDTH - 36., CENTER.y)
                    };
                    w.bosses.boss_pos[0] = p;
                    if scene == 1 {
                        for i in -4..=4 {
                            st::try_spawn_wall_with_presentation(
                                &mut self.fx,
                                w,
                                p + vec2(90., 50. * i as f32),
                            );
                        }
                    }
                    spawn_single_mob_at_pos_with_elite(w, 3, p - Vec2::X * 190., false);
                }
                3 | 5 => {
                    let n = if scene == 3 { 18 } else { 1000 };
                    for i in 0..n {
                        let tier = if scene == 3 { i + 1 } else { i % 6 + 1 };
                        let offset = if scene == 3 {
                            match i {
                                16 => vec2(100., 184.),
                                17 => vec2(305., 184.),
                                12..=15 => vec2((i - 12) as f32 * 95. - 341., 167.),
                                _ => vec2(
                                    (i % 6) as f32 * 125. - 312.5,
                                    (i / 6) as f32 * 129. - 163.,
                                ),
                            }
                        } else {
                            Vec2::from_angle(i as f32 * 2.399963) * (70. + (i as f32).sqrt() * 17.)
                        };
                        spawn_single_mob_at_pos_with_elite(w, tier as u8, CENTER + offset, false);
                    }
                    self.zoom = if scene == 3 { 1.02 } else { 0.55 };
                }
                4 => {
                    w.add_coop_boss(2, CENTER + Vec2::X * 42., "Партнёр", 1);
                    w.bosses.boss_health[1].current = 0.;
                }
                6 => {
                    for i in 0..16 {
                        st::try_spawn_tier_altar_with_presentation(
                            &mut self.fx,
                            w,
                            CENTER
                                + vec2((i % 8) as f32 * 200. - 700., (i / 8) as f32 * 400. - 200.),
                            i + 1,
                        );
                    }
                    self.zoom = 0.48;
                }
                _ => spawn_blood_altar_with_presentation(&mut self.fx, w, CENTER - Vec2::X * 280.),
            }
        });
        w.rebuild_spatial_grid();
        self.fx.clear_transient_visuals();
        self.cam = self.tracked();
        self.mark = self.cam + Vec2::X * 180.;
        self.fx.drain_audio_events().for_each(drop);
    }
    pub fn step(&mut self, movement: Vec2, aim: Vec2) -> bool {
        if tick::match_finished(&self.world) {
            self.paused = true;
            return false;
        }
        if self.wave != 0 && self.world.simulation_tick >= self.next_wave {
            let result = self.spawn();
            if let Err(e) = result {
                self.note(false, e);
                self.wave = 0;
            } else {
                self.next_wave = self.world.simulation_tick + WAVES[self.wave];
            }
        }
        let start = Instant::now();
        let input = self.player().then_some(BossInput {
            movement,
            aim,
            dash: std::mem::take(&mut self.pending_dash),
        });
        self.walks.before_tick(&self.world.bosses);
        let ran =
            tick::step_match_with_presentation(&mut self.fx, &mut self.world, input, |w, p| {
                if self.director_bot {
                    crate::ai::simulation::update_director_policy_with_presentation(
                        p,
                        w,
                        w.game_time,
                        &self.policy,
                    );
                }
            })
            .is_some();
        Probe::push(&mut self.probe.ticks, start.elapsed().as_secs_f32() * 1000.);
        if tick::match_finished(&self.world) {
            self.paused = true;
            self.note(true, "Матч окончен · F5 повторяет сцену");
        }
        ran
    }
    fn spawn(&mut self) -> Response {
        let n = AMOUNTS[self.count];
        let radius = RADII[self.radius];
        let center = if self.layout == 0 {
            self.mark
        } else {
            self.tracked()
        };
        insist(
            n + self.world.mobs.len() <= LIMIT,
            "Лимит ручного спавна: 20 000",
        )?;
        insist(self.tier < 17 || n <= 8, "QA: не более 8 героев за раз")?;
        insist(
            self.tier < 17 || self.world.mobs.iter().filter(|m| m.is_hero).count() + n <= 16,
            "QA: уже 16 героев",
        )?;
        self.world.run_authoritative(|w| {
            w.mobs.reserve(n);
            for i in 0..n {
                let v = match self.layout {
                    0 => {
                        Vec2::from_angle(i as f32 * 2.399963)
                            * radius
                            * (i as f32 / n as f32).sqrt()
                    }
                    1 => Vec2::from_angle(i as f32 * std::f32::consts::TAU / n as f32) * radius,
                    _ => {
                        (self.mark - center).normalize_or_zero() * radius
                            + Vec2::Y * (((i as f32 + 0.5) / n as f32 - 0.5) * radius)
                    }
                };
                spawn_single_mob_at_pos_with_elite(w, self.tier, center + v, self.elite);
            }
        });
        self.world.rebuild_spatial_grid();
        ok(format!(
            "QA: T{:02} +{n} · всего {}",
            self.tier,
            self.world.mobs.len()
        ))
    }
    pub fn command(&mut self, cmd: Command) {
        execute_command_with_presentation(&mut self.fx, &mut self.world, cmd);
    }
    fn perk(&mut self, choice: PerkChoice) {
        self.world.run_authoritative(|w| {
            boss_ai::apply_perk_choice_with_presentation(&mut self.fx, w, self.target, choice)
        });
    }
    // Test payload lives for one collision pass, not a direct health modification.
    fn shot(&mut self, boss: bool) -> Response {
        let w = &mut self.world;
        let pos = if boss {
            w.bosses.boss_pos[self.target]
        } else {
            w.mobs
                .iter()
                .filter(|m| m.health.is_alive())
                .min_by(|a, b| {
                    a.pos
                        .distance_squared(self.mark)
                        .total_cmp(&b.pos.distance_squared(self.mark))
                })
                .ok_or("Нет живой цели")?
                .pos
        };
        insist(w.projectiles.len() < 10000, "Много снарядов: очистите поле")?;
        let id = w.alloc_id();
        w.projectiles.push(ProjectileEntity {
            id,
            pos,
            prev_pos: pos,
            vel: Vec2::X,
            damage: HITS[self.force],
            damage_type: DAMAGE[self.kind],
            armor_penetration: 0.,
            lifetime: 0.2,
            radius: 7.,
            pierce: 1,
            faction: if boss {
                Faction::Director
            } else {
                Faction::Boss
            },
            owner_boss_id: (!boss).then_some(w.bosses.id[self.target]),
            source_weapon: None,
            homing_strength: 0.,
        });
        ok("Контактный снаряд · N для расчёта")
    }
    fn clean(&mut self) {
        let w = &mut self.world;
        w.projectiles.clear();
        w.black_holes.clear();
        w.acid_pools.clear();
        w.gems.clear();
        w.replace_replicated_arcs([]);
        w.bosses.death_ray_active.fill(None);
        self.fx = PresentationState::interactive();
    }
    // Paid shop action: never overwrite the forced-spawn palette.
    pub fn squad(&mut self, tier: u8, all: bool) -> Response {
        let w = &self.world;
        let all = all && tier < 17;
        insist((1..=18).contains(&tier), "Пустая карта")?;
        let cfg = get_squad_config(tier);
        let d = w.directors.row(0);
        insist(
            d.total_points_spent >= cfg.unlock_spent_threshold,
            "Тир закрыт: проверьте траты",
        )?;
        insist(d.points >= cfg.cost, "Не хватает душ")?;
        insist(
            w.mobs.len() + cfg.count * (if all { 50 } else { 1 }) * w.bosses.len() <= LIMIT,
            "Лимит ручного спавна: 20 000",
        )?;
        if tier >= 17 {
            insist(d.hero_cooldown <= 0., "Герой на откате")?;
            insist(!w.mobs.visible().any_live_hero(), "Герой уже в бою")?;
            insist(
                !w.structures
                    .iter()
                    .any(|s| s.structure_type == STRUCTURE_OBELISK && s.is_active),
                "Активен обелиск",
            )?;
        }
        let before = w.mobs.len();
        self.command(if all {
            Command::SpawnSquadMax {
                director_id: d.id,
                tier,
            }
        } else {
            Command::SpawnSquad {
                director_id: d.id,
                tier,
            }
        });
        let n = self.world.mobs.len() - before;
        insist(n > 0, "Отказ: герой, обелиск или откат")?;
        self.world.rebuild_spatial_grid();
        ok(format!(
            "Покупка: +{n} · осталось {:.0} душ",
            self.world.directors.points[0]
        ))
    }
    pub fn build_at(&mut self, wall: bool, paid: bool, tier: u8, mark: Vec2) -> Response {
        let w = &mut self.world;
        let n = w.structures.len();
        insist(n < 1000, "Лимит построек QA")?;
        insist(wall || tier <= 16, "У T17 и T18 нет алтаря")?;
        if paid {
            let director_id = w.directors.row(0).id;
            self.command(Command::PlaceStructure {
                director_id,
                structure_type: if wall {
                    STRUCTURE_WALL
                } else {
                    structure_type_for_altar_tier(tier)
                },
                pos: mark.into(),
            });
        } else {
            w.run_authoritative(|w| {
                if wall {
                    st::try_spawn_wall_with_presentation(&mut self.fx, w, mark)
                } else {
                    st::try_spawn_tier_altar_with_presentation(&mut self.fx, w, mark, tier)
                }
            });
        }
        insist(
            self.world.structures.len() > n,
            if paid {
                "Отказ: место, цена или откат"
            } else {
                "Место занято или близко к боссу"
            },
        )?;
        ok(if paid {
            "Постройка куплена"
        } else {
            "QA: постройка без списания"
        })
    }
    pub fn run(&mut self, op: Op) -> Response {
        use Op::*;
        let a = self.target;
        let w = &mut self.world;
        match op {
            Inspect => {
                self.inspect = !self.inspect;
                ok(if self.inspect {
                    "Ближайший живой моб к метке"
                } else {
                    "Инспектор скрыт"
                })
            }
            Cap => {
                insist(
                    self.paused && w.simulation_tick == 0,
                    "Лимит меняется на паузе в тике 0",
                )?;
                let seconds = match w.match_rules.cap_ticks() {
                    20400 => 5.,
                    100 => 60.,
                    1200 => 600.,
                    12000 => 1800.,
                    _ => 1020.,
                };
                w.match_rules = MatchRules::with_cap_seconds(seconds);
                ok(format!("Лимит матча: {seconds:.0} с"))
            }
            Attribute(k) => {
                insist(
                    w.bosses.level_up_options[a].is_none(),
                    "Сначала примите награду",
                )?;
                insist(w.bosses.boss_health[a].is_alive(), "Цель без сознания")?;
                let choice = match k {
                    0 => PerkChoice::LimitBreakTitanVigor,
                    1 => PerkChoice::LimitBreakAdaptiveArmor,
                    _ => {
                        insist(
                            w.bosses.boss_inventory[a].bonus_move_speed_multiplier < 3.,
                            "Лимит QA для скорости",
                        )?;
                        PerkChoice::LimitBreakPredatorSpeed
                    }
                };
                self.perk(choice);
                ok("QA: усиление босса через PerkChoice")
            }
            Pause => {
                insist(!tick::match_finished(w), "Матч окончен · R для сброса")?;
                self.paused = !self.paused;
                self.clock.reset();
                ok(if self.paused {
                    "Пауза"
                } else {
                    "Симуляция идёт"
                })
            }
            Reset | Scene(_) | Seed(_) => {
                let mut i = self.scene;
                if let Scene(v) = op {
                    i = v;
                }
                if let Seed(d) = op {
                    self.seed = self.seed.wrapping_add_signed(d);
                }
                let role = self.player();
                self.reset(i);
                self.world.bosses.human_controlled[0] = role;
                ok(format!("{} · seed {}", SCENES[i], self.seed))
            }
            Speed => {
                shift(&mut self.rate, 1, SPEEDS.len());
                ok(format!("Скорость ×{}", SPEEDS[self.rate]))
            }
            Role => {
                let is_boss = !w.bosses.human_controlled[0];
                w.bosses.human_controlled[0] = is_boss;
                w.bosses.level_up_options[0] = None;
                self.pending_dash = false;
                self.director_bot = false;
                ok(if is_boss {
                    "За босса №1 · WASD, Shift"
                } else {
                    "За Режиссёра · босс под ИИ"
                })
            }
            Bot => {
                insist(self.player(), "Сначала выберите роль босса")?;
                self.director_bot = !self.director_bot;
                ok(if self.director_bot {
                    "ИИ Директора: базовая политика"
                } else {
                    "Директор вручную"
                })
            }
            Dash => {
                insist(w.bosses.human_controlled[0], "Рывок только для роли босса")?;
                insist(w.bosses.boss_dash_cooldown[0] <= 0., "Рывок на перезарядке")?;
                self.pending_dash = true;
                ok("Босс №1: рывок на следующем тике")
            }
            Tier(t) => {
                self.tier = t;
                ok(get_squad_config(t).name)
            }
            Count(d) => {
                shift(&mut self.count, d, AMOUNTS.len());
                ok(format!("Группа: {}", AMOUNTS[self.count]))
            }
            Radius(d) => {
                shift(&mut self.radius, d, RADII.len());
                ok(format!("Радиус: {} px", RADII[self.radius]))
            }
            Layout => {
                shift(&mut self.layout, 1, 3);
                ok(["По метке", "Вокруг цели", "Линия у цели"][self.layout])
            }
            Elite => {
                self.elite = !self.elite;
                ok(if self.elite {
                    "Элита T01–16"
                } else {
                    "Обычный шанс элиты"
                })
            }
            Wave => {
                shift(&mut self.wave, 1, WAVES.len());
                self.next_wave = w.simulation_tick + WAVES[self.wave];
                ok(if self.wave == 0 {
                    "Волны отключены"
                } else {
                    "QA: повтор выбранной группы"
                })
            }
            Spawn => self.spawn(),
            Squad(all) => self.squad(self.tier, all),
            Purge => {
                w.mobs.clear();
                w.rebuild_spatial_grid();
                self.wave = 0;
                self.clean();
                ok("Мобы, повторы, дроп и эффекты убраны")
            }
            ClearFx => {
                self.clean();
                ok("Убраны снаряды, зоны, дроп и FX")
            }
            AddBoss => {
                let id = (w.bosses.len() + 1) as u8;
                insist(w.bosses.len() < MAX_BOSSES, "Лимит команды: 8")?;
                insist(
                    w.add_coop_boss(id, self.mark, format!("QA {id}"), 0),
                    "Не удалось добавить союзника",
                )?;
                ok(format!("Союзник №{id}: локальный ИИ"))
            }
            Target => {
                shift(&mut self.target, 1, w.bosses.len());
                ok(format!("Цель №{}", self.target + 1))
            }
            Heal | FloorHp => {
                let h = &mut w.bosses.boss_health[a];
                h.current = if op == Heal { h.max } else { 1. };
                ok(format!("QA · HP {:.0}", h.current))
            }
            Armor(d) => {
                let v = &mut w.bosses.boss_resistances[a].flat_armor;
                *v = (*v + d as f32).clamp(0., 500.);
                ok(format!("Броня {:.0}", v))
            }
            Barrier => {
                let v = &mut w.bosses.boss_inventory[a].astral_cloak_charges;
                *v = if *v == 0 { 3 } else { 0 };
                ok(format!("QA: заряды барьера {v}"))
            }
            Guard => {
                w.bosses.boss_invulnerable_timer[a] = 10.;
                ok("Неуязвимость: 10 с")
            }
            Poison => {
                w.bosses.boss_poison_timer[a] = 5.;
                w.bosses.boss_poison_dps[a] = 35.;
                ok("Яд: 5 с, 35/с до сопротивления")
            }
            Cure => {
                w.bosses.boss_poison_dps[a] = 0.;
                w.bosses.boss_poison_timer[a] = 0.;
                w.bosses.boss_invulnerable_timer[a] = 0.;
                ok("Яд и неуязвимость сняты")
            }
            Refresh => {
                for slot in &mut w.bosses.boss_inventory[a].weapons {
                    slot.cooldown_timer = 0.;
                }
                w.bosses.boss_dash_cooldown[a] = 0.;
                w.directors.hero_cooldown[0] = 0.;
                w.directors.altar_cooldown[0] = 0.;
                w.directors.altar_tier_cooldowns[0].fill(0.);
                w.directors.wall_cooldown[0] = 0.;
                w.directors.squad_cooldowns[0].fill(0.);
                ok("Сброс: рывок, навыки, Директор")
            }
            Move | Edge => {
                w.bosses.boss_pos[a] = if op == Edge {
                    vec2(MAP_WIDTH - 35., CENTER.y)
                } else {
                    self.mark
                };
                w.bosses.boss_vel[a] = Vec2::ZERO;
                w.bosses.waypoints[a].clear();
                self.walks = Default::default();
                self.follow = true;
                ok("QA: цель перемещена")
            }
            Shot(b) => self.shot(b),
            Force(d) => {
                shift(&mut self.force, d, HITS.len());
                ok(format!("Базовый урон {}", HITS[self.force]))
            }
            Kind => {
                shift(&mut self.kind, 1, DAMAGE.len());
                ok(TYPES[self.kind])
            }
            Status(s) => {
                let mut n = 0;
                for i in 0..w.mobs.len() {
                    let m = w.mobs.row_mut(i);
                    if m.tier != self.tier {
                        continue;
                    }
                    match s {
                        0 => m.status.apply_burn_from(5., 5., Some(w.bosses.id[a])),
                        1 => m.status.apply_poison_from(5., 5., Some(w.bosses.id[a])),
                        2 => m.status.apply_slow(5., 0.6),
                        3 => m.status.apply_freeze(5.),
                        _ => *m.status = StatusEffects::default(),
                    }
                    n += 1;
                }
                insist(n > 0, "Нет мобов выбранного тира")?;
                ok(format!(
                    "T{:02}: {} · {n}",
                    self.tier,
                    ["огонь", "яд", "медленно", "лёд", "сброс"][s]
                ))
            }
            Drop(magnet) => {
                insist(w.gems.len() < 10000, "Слишком много предметов")?;
                let id = w.alloc_id();
                w.insert_dropped_gem(SoulGemEntity {
                    id,
                    pos: self.mark,
                    xp_value: 65.,
                    is_magnet: magnet,
                });
                ok(if magnet {
                    "Магнит на метке"
                } else {
                    "Кристалл 65 XP на метке"
                })
            }
            Readout => {
                self.probe = Default::default();
                ok("Новая выборка таймингов")
            }
            Souls(d) => {
                let x = &mut w.directors.points[0];
                *x = (*x + d as f32).clamp(0., 100000.);
                ok(format!("Души: {x:.0}"))
            }
            Income(d) => {
                let x = &mut w.directors.income_rate[0];
                *x = (*x + d as f32).clamp(0., 500.);
                ok(format!("Доход: {x:.0}"))
            }
            Unlock => {
                let d = &mut w.directors.total_points_spent[0];
                *d = (*d).max(
                    (1..=18)
                        .map(|t| get_squad_config(t).unlock_spent_threshold)
                        .fold(0., f32::max),
                );
                ok(format!("QA: порог расходов {d:.0}"))
            }
            Grade(g, all) => {
                let director_id = w.directors.row(0).id;
                let before = w.directors.total_points_spent[0];
                self.command(if all {
                    Command::UpgradeDirectorGradeMax {
                        director_id,
                        grade_type: g,
                    }
                } else {
                    Command::UpgradeDirectorGrade {
                        director_id,
                        grade_type: g,
                    }
                });
                let diff = self.world.directors.total_points_spent[0] - before;
                insist(diff > 0., "Не хватает душ или достигнут максимум")?;
                ok(format!("Улучшение: −{diff:.0} душ"))
            }

            Build(wall, paid) => self.build_at(wall, paid, self.tier, self.mark),
            Row => {
                insist(w.structures.len() < 992, "Лимит построек QA")?;
                let before = w.structures.len();
                w.run_authoritative(|w| {
                    for k in -4..=4 {
                        st::try_spawn_wall_with_presentation(
                            &mut self.fx,
                            w,
                            self.mark + Vec2::Y * k as f32 * st::BUILD_GRID_SIZE,
                        );
                    }
                });
                let n = w.structures.len() - before;
                insist(n > 0, "Ряд полностью занят")?;
                ok(format!("QA: поставлено стен {n}/9"))
            }
            Remove | ClearStructures => {
                let s = &mut w.structures;
                let before = s.len();
                let mark = self.mark;
                s.retain(|e| {
                    e.structure_type == STRUCTURE_OBELISK
                        || (op == Remove && e.pos.distance(mark) > e.radius + 30.)
                });
                w.structure_contributors.retain(|id, _| s.id.contains(id));
                insist(before > s.len(), "Нет стены или алтаря под меткой")?;
                ok(format!("Убрано построек: {}", before - s.len()))
            }
            Cycle => {
                insist(
                    !w.mobs.visible().any_live_hero(),
                    "Герой блокирует активацию",
                )?;
                insist(
                    !w.structures
                        .iter()
                        .any(|s| s.structure_type == STRUCTURE_OBELISK && s.is_active),
                    "Обелиск уже активен",
                )?;
                w.obelisk_cycle_timer = 0.;
                ok("N: активация по правилам игры")
            }
            Breach | Locate => {
                let s = w
                    .structures
                    .iter_mut()
                    .find(|s| *s.structure_type == STRUCTURE_OBELISK && *s.is_active)
                    .ok_or("Нет активного обелиска")?;
                self.mark = *s.pos;
                self.cam = self.mark;
                self.follow = false;
                if op == Breach {
                    *s.state_timer = 0.01;
                    ok("N: прорыв у выбранного обелиска")
                } else {
                    ok("Камера у активного обелиска")
                }
            }
            Fountain => {
                let mut n = 0;
                for s in w.structures.iter_mut() {
                    if let Some(tier) = st::altar_tier_from_structure_type(*s.structure_type) {
                        *s.spawn_timer = st::altar_spawn_interval(tier);
                        n += 1;
                    }
                }
                insist(n > 0, "Нет алтарей")?;
                ok(format!("N: созрели алтари · {n}"))
            }
            Level | Relic => {
                insist(w.bosses.boss_health[a].is_alive(), "Цель без сознания")?;
                if op == Level {
                    let inv = &w.bosses.boss_inventory[a];
                    let delta = inv.xp_to_next_level - inv.current_xp;
                    w.grant_boss_player_xp(w.bosses.id[a], delta + 0.01);
                } else {
                    w.bosses.pending_relic_choices[a] += 1;
                }
                w.run_authoritative(|w| {
                    crate::ecs::systems::coop::apply_pending_level_ups_with_presentation(
                        &mut self.fx,
                        w,
                        a,
                    )
                });
                ok(if w.bosses.level_up_options[a].is_some() {
                    "Выберите награду ниже"
                } else {
                    "Награда: авторазбор ИИ / бонус"
                })
            }
            Pick(i) => {
                let options = w.bosses.level_up_options[a]
                    .as_ref()
                    .ok_or("Нет предложения")?;
                insist(i < options.len(), "Такого варианта нет")?;
                let id = w.bosses.id[a];
                self.command(Command::SelectPerk {
                    player_id: id,
                    choice_index: i as u8,
                });
                insist(
                    self.world.bosses.level_up_options[a].is_none(),
                    "Выбор не применён",
                )?;
                ok(format!("Награда {} принята", i + 1))
            }
            Weapon(d) => {
                shift(&mut self.weapon, d, EVOLUTION_RECIPES.len());
                ok(
                    crate::content::weapons::get_weapon_def(EVOLUTION_RECIPES[self.weapon].base)
                        .name,
                )
            }
            Passive(d) => {
                shift(&mut self.passive, d, ALL_PASSIVES.len());
                ok(crate::content::passives::get_passive_def(ALL_PASSIVES[self.passive]).name)
            }
            Upgrade | Learn | Evolve | LimitBreak(_) => {
                insist(w.bosses.boss_health[a].is_alive(), "Цель без сознания")?;
                let inv = &w.bosses.boss_inventory[a];
                insist(
                    w.bosses.level_up_options[a].is_none(),
                    "Сперва примите награду",
                )?;
                let recipe = &EVOLUTION_RECIPES[self.weapon];
                let p = ALL_PASSIVES[self.passive];
                let result = match op {
                    Upgrade => {
                        insist(!inv.has_weapon(recipe.evolved), "Уже есть эволюция")?;
                        insist(
                            inv.get_weapon(recipe.base)
                                .map_or(inv.weapons.len() < MAX_WEAPON_SLOTS, |s| {
                                    s.level < MAX_WEAPON_LEVEL
                                }),
                            "Все слоты заняты или максимум",
                        )?;
                        PerkChoice::UpgradeWeapon(recipe.base)
                    }
                    Learn => {
                        let lv = inv.get_passive_level(p);
                        insist(
                            lv < MAX_PASSIVE_LEVEL
                                && (lv > 0 || inv.passives.len() < MAX_PASSIVE_SLOTS),
                            "Все слоты заняты или максимум",
                        )?;
                        PerkChoice::UpgradePassive(p)
                    }
                    Evolve => {
                        let slot = inv
                            .weapons
                            .iter()
                            .position(|s| s.kind == recipe.base)
                            .ok_or("Нет исходного навыка")?;
                        insist(
                            inv.can_evolve(slot) == Some(recipe.evolved),
                            "Нужны ур. 8 и связанная пассивка",
                        )?;
                        PerkChoice::EvolveWeapon {
                            from: recipe.base,
                            to: recipe.evolved,
                        }
                    }
                    LimitBreak(k) => {
                        let weapon_idx = inv
                            .weapons
                            .iter()
                            .position(|x| x.kind == recipe.base || x.kind == recipe.evolved)
                            .ok_or("Сперва добавьте навык")?;
                        let slot = &inv.weapons[weapon_idx];
                        insist(slot.limit_break_level < 20, "Лимит QA: 20 усилений")?;
                        let name = crate::content::weapons::get_weapon_def(slot.kind)
                            .name
                            .to_owned();
                        match k {
                            0 => PerkChoice::LimitBreakDamage { weapon_idx, name },
                            1 => PerkChoice::LimitBreakCooldown { weapon_idx, name },
                            _ => PerkChoice::LimitBreakProjectiles { weapon_idx, name },
                        }
                    }
                    _ => unreachable!(),
                };
                self.perk(result);
                ok("QA: эффект применён через PerkChoice")
            }
            Partner => {
                let p = EVOLUTION_RECIPES[self.weapon].passive;
                self.passive = ALL_PASSIVES
                    .iter()
                    .position(|&v| v == p)
                    .ok_or("Партнёр не найден")?;
                ok("Выбрана связанная пассивка")
            }
            Camera => {
                self.follow = false;
                self.cam = self.mark;
                ok("Камера на метке")
            }
            Zoom(d) => {
                self.zoom = (self.zoom + 0.1 * d as f32).clamp(0.2, 2.);
                ok(format!("Масштаб ×{:.1}", self.zoom))
            }
            MarkCenter => {
                self.mark = self.tracked();
                ok("Метка на цели")
            }
            Track => {
                self.follow = true;
                ok("Камера следует за целью")
            }
            _ => Err("Нет обработчика в симуляции"),
        }
    }
}
