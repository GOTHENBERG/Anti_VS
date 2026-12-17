use super::super::data::{DisplayText, rounded_key};
use super::super::panels::draw_world_entity_tooltip;
use crate::ai::sensors::{BOSS_OBS_SIZE, DIRECTOR_INPUT_SIZE};
use crate::content::mobs::get_squad_config;
use crate::ecs::components::inventory::{MAX_PASSIVE_SLOTS, MAX_WEAPON_SLOTS};
use crate::window_presentation::{RenderFrame};
use crate::render::font::GameFonts;
use macroquad::prelude::*;
use std::sync::LazyLock;

static SENSOR_SCHEMA_LABEL: LazyLock<String> = LazyLock::new(|| {
    format!("Входы нейросетей: Босс {BOSS_OBS_SIZE} | Директор {DIRECTOR_INPUT_SIZE}")
});

#[derive(Default)]
pub(super) struct WorldHover {
    boss_health: DisplayText<(u64, u64, u64)>,
    inventory: DisplayText<(u32, usize, usize)>,
    brain: DisplayText<(usize, u32, Option<u64>)>,
    structure_health: DisplayText<(u64, u64, u64)>,
    squad: DisplayText<u8>,
    mob_stats: DisplayText<(u64, u64, u64, u64)>,
    burn: DisplayText<u64>,
    poison: DisplayText<u64>,
}

fn first_structure_at(world: &crate::ecs::world::MatchView<'_>, position: Vec2) -> Option<usize> {
    world.structures.pos.iter().zip(world.structures.radius.iter())
        .position(|(&pos, &radius)| position.distance(pos) < radius + 18.0)
}

fn first_mob_at(world: &crate::ecs::world::MatchView<'_>, position: Vec2) -> Option<usize> {
    let positions = world.mobs.positions();
    let radii = world.mobs.radii();
    let mut selected = None;
    world.spatial_grid.any_nearby(position, 28.0, |slot| {
        let overlaps = positions.get(slot).zip(radii.get(slot))
            .is_some_and(|(&pos, &radius)| position.distance(pos) < radius + 12.0);
        if overlaps {
            selected = Some(slot);
        }
        overlaps
    });
    selected
}

impl WorldHover {
    pub(super) fn draw(
        &mut self,
        frame: &RenderFrame<'_>,
        position: Vec2,
        mouse: Vec2,
        size: Vec2,
        fonts: &GameFonts,
    ) {
        let world = &frame.state;
        let draw =
            |rows: &[(&str, Color)]| draw_world_entity_tooltip(mouse, rows, size.x, size.y, fonts);
        let boss = world.bosses.row(0);
        if position.distance(boss.boss_pos) < 36.0 {
            let state = if boss.boss_still_time >= 1.2 {
                ("[МЕДИТАЦИЯ ПОКОЯ] (+2% HP/с, +30 XP/с)", GREEN)
            } else if boss.boss_dash_cooldown <= 0.0 {
                ("[РЫВОК ГОТОВ] (8-лучевой Dash)", GOLD)
            } else {
                ("[АКТИВНЫЙ БОЙ] (Кайтинг орд)", SKYBLUE)
            };

            let brain = if let Some(model) = &frame.boss_model {
                let synapses = model.total_synapses;
                let generation = model.generation;
                let fitness = model.fitness;
                let score =
                    (synapses == 0 && fitness.is_finite()).then(|| rounded_key(fitness, 1.0));
                let key = (synapses, generation, score);
                let label = if synapses > 0 {
                    self.brain.get(
                        key,
                        format_args!(
                            "[НЕЙРОСЕТЬ БОССА] {synapses} параметров, поколение {generation}"
                        ),
                    )
                } else if score.is_some() {
                    self.brain.get(
                        key,
                        format_args!(
                            "[ОБУЧЕННЫЙ ИИ] Модель (Поколение {generation}, Фитнес {fitness:.0})"
                        ),
                    )
                } else {
                    self.brain.get(
                        key,
                        format_args!(
                            "[ОБУЧЕННЫЙ ИИ] Модель (Поколение {generation}, без актуальной оценки)"
                        ),
                    )
                };
                (label, GOLD)
            } else {
                ("[БАЗОВЫЙ ИИ] Потенциальные поля", LIGHTGRAY)
            };
            let hp = boss.boss_health.current;
            let max_hp = boss.boss_health.max;
            let armor = boss.boss_resistances.flat_armor;
            let health = self.boss_health.get(
                (
                    rounded_key(hp, 1.0),
                    rounded_key(max_hp, 1.0),
                    rounded_key(armor, 10.0),
                ),
                format_args!("Здоровье: {hp:.0} / {max_hp:.0} HP | Броня: {armor:.1}"),
            );
            let level = boss.boss_inventory.level;
            let weapons = boss.boss_inventory.weapons.len();
            let passives = boss.boss_inventory.passives.len();
            let inventory = self.inventory.get((level, weapons, passives),
                format_args!("Уровень: {level} | Оружий: {weapons}/{MAX_WEAPON_SLOTS} | Пассивок: {passives}/{MAX_PASSIVE_SLOTS}"));
            draw(&[
                ("[БОСС-ГЕРОЙ] АВТОНОМНЫЙ ПЕРСОНАЖ", YELLOW),
                (health, WHITE),
                (inventory, LIGHTGRAY),
                state,
                brain,
                (&SENSOR_SCHEMA_LABEL, LIGHTGRAY),
            ]);
            return;
        }

        if let Some(slot) = first_structure_at(world, position) {
            let st = world.structures.row(slot);
            let hp = st.health.current;
            let max_hp = st.health.max;
            let armor = st.resistances.flat_armor;
            let health = self.structure_health.get(
                (
                    rounded_key(hp, 1.0),
                    rounded_key(max_hp, 1.0),
                    rounded_key(armor, 1.0),
                ),
                format_args!("Здоровье: {hp:.0} / {max_hp:.0} HP | Броня: {armor:.0}"),
            );
            match st.structure_type {
                crate::content::structures::STRUCTURE_WALL => {
                    draw(&[("[СТЕНА] Баррикада", SKYBLUE), (health, WHITE)])
                }
                crate::content::structures::STRUCTURE_OBELISK => {
                    draw(&[("[ОБЕЛИСК] Инфернальный разлом", PURPLE), (health, WHITE)])
                }
                kind if crate::content::structures::is_altar_structure_type(kind) => draw(&[
                    ("[АЛТАРЬ КРОВИ] Инфернальная структура", PURPLE),
                    (health, WHITE),
                    ("+3.0 Очков Душ каждые 2 сек к доходу Директора", GREEN),
                    (
                        "Аура Крови: лечит союзных мобов на +35 HP каждые 3 сек в радиусе 180px",
                        SKYBLUE,
                    ),
                    (
                        "[УЯЗВИМОСТЬ] Разрушаем: Босс атакует и уничтожает алтарь!",
                        ORANGE,
                    ),
                ]),
                _ => draw(&[("Структура", WHITE), (health, WHITE)]),
            }
            return;
        }

        let Some(slot) = first_mob_at(world, position) else { return };
        let mob = world.mobs.row(slot);
        let tier = mob.tier;
        let name = get_squad_config(tier).name;
        let squad = self
            .squad
            .get(tier, format_args!("[ОТРЯД] {name} (Тир {tier})"));
        let hp = mob.health.current;
        let max_hp = mob.health.max;
        let speed = world.mob_speeds.get(slot).copied().unwrap_or_default();
        let armor = world.mob_resistances.get(slot).map_or(0.0, |r| r.flat_armor);
        let stats = self.mob_stats.get(
            (
                rounded_key(hp, 1.0),
                rounded_key(max_hp, 1.0),
                rounded_key(speed, 1.0),
                rounded_key(armor, 1.0),
            ),
            format_args!("HP: {hp:.0} / {max_hp:.0} | Скорость: {speed:.0} | Броня: {armor:.0}"),
        );
        let mut rows = [
            (squad, WHITE),
            (stats, LIGHTGRAY),
            ("", WHITE),
            ("", WHITE),
            ("", WHITE),
        ];
        let mut count = 2;
        if mob.status.burn_timer > 0.0 {
            let dps = mob.status.burn_dps;
            rows[count] = (
                self.burn.get(
                    rounded_key(dps, 1.0),
                    format_args!("[ОЖОГ] -{dps:.0} HP/сек"),
                ),
                ORANGE,
            );
            count += 1;
        }
        if mob.status.is_frozen() {
            rows[count] = ("[ЗАМОРОЗКА] Полностью обездвижен", SKYBLUE);
            count += 1;
        } else if mob.status.slow_timer > 0.0 {
            rows[count] = ("[ЗАМЕДЛЕНИЕ] Скорость снижена на 50%", SKYBLUE);
            count += 1;
        }
        if mob.status.poison_timer > 0.0 {
            let dps = mob.status.poison_dps;
            rows[count] = (
                self.poison.get(
                    rounded_key(dps, 1.0),
                    format_args!("[ТОКСИН] -{dps:.0} HP/сек"),
                ),
                LIME,
            );
            count += 1;
        }
        draw(&rows[..count]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_labels_identify_the_sensor_schema_for_each_role() {
        let label = &*SENSOR_SCHEMA_LABEL;
        assert!(label.contains(&format!("Босс {}", crate::ai::neural_net::INPUT_SIZE)));
        assert!(label.contains(&format!(
            "Директор {}",
            crate::ai::neural_net::DIRECTOR_INPUT_SIZE
        )));
    }
}

#[cfg(test)]
#[path = "world_hover/selection_contract.rs"]
mod selection_contract;
