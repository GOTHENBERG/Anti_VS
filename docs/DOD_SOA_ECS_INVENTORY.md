# Anti_VS. Карта полей и файлов на 14 декабря 2026 года

Приложение к [плану полного перехода](DOD_SOA_ECS_EXECPLAN.md). [Схемы](#schemas) · [Вложенные данные](#nested) · [Рабочие входы Rust и Cargo](#files) · [Смежные инструменты](#tools)

Это исходная опись, которую нужно дополнить фактическими читателями, писателями и замерами в S01. В ней две разные единицы учёта. Одна строка поля описывает колонку схемы. Одна строка файла закрепляет за ним ведущие задания, включая тесты и проверку границ. Наличие файла в описи не означает, что в нём найдена ошибка.

<a id="schemas"></a>

## Восемь таблиц матча

Вручную проверены объявления двух частей `MobTable` и семи применений `packed_table!`. Учтены поля блоков `VisibleMobs`, `SimulationColumns`, `copy` и `borrow`. Ресурс `AcidPoolTable.next_id`, производные виды строк и группы ниже не добавляются к 129.

| Семейство | Всего | Скаляр или тег | Раскрыть | Основная миграция |
|---|---:|---:|---:|---|
| [Мобы](#mobs) | 23 | 13 | 10 | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| [Снаряды](#projectiles) | 14 | 9 | 5 | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| [Кристаллы](#gems) | 4 | 3 | 1 | [S06.2](DOD_SOA_ECS_EXECPLAN.md#s06-2) |
| [Строения](#structures) | 13 | 10 | 3 | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| [Кислотные лужи](#acid_pools) | 8 | 6 | 2 | [S06.4](DOD_SOA_ECS_EXECPLAN.md#s06-4) |
| [Чёрные дыры](#black_holes) | 10 | 9 | 1 | [S06.5](DOD_SOA_ECS_EXECPLAN.md#s06-5) |
| [Боссы](#bosses) | 38 | 22 | 16 | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| [Директоры](#directors) | 19 | 17 | 2 | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| **Итого** | **129** | **89** | **40** | |

40 составных колонок включают 17 непосредственных `Vec2`, три `Health`, три `Resistances`, один `StatusEffects`, три фиксированных массива, десять `Option`, по одному `String`, `BossInventory` и `VecDeque<Vec2>`. Вложенные `Vec2` внутри `Option` второй раз не считаются. Числа не измеряют процент завершения или объём работы.

Каждый перечисленный лист получает отдельный срез по плотному индексу семейства. Имя владельца и путь до поля входят в имя колонки. У условных данных читать полезную часть только при установленном признаке. Для отключённого значения сохранять прежнюю семантику повторного включения. Внешний ID доступен на чтение. Поколения и индексы S02 не добавлять во внешний пакет.

<a id="mobs"></a>

### Мобы

[Объявление](../src/ecs/mobs.rs) · 23 полей.

| Поле | Текущий тип | Целевое размещение | Шаг |
|---|---|---|---|
| `id` | `usize` | Стабильный ID, регистрация и перемещение только через S02 | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `target_boss_id` | `Option<u8>` | `present` и ID игрока, проверяемый при разрешении | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `pos` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `vel` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `health` | `Health` | `current` и `max` | [S05.1](DOD_SOA_ECS_EXECPLAN.md#s05-1) |
| `status` | `StatusEffects` | Таймеры, сила, признаки, владельцы по [схеме статусов](#nested) | [S05.1](DOD_SOA_ECS_EXECPLAN.md#s05-1) |
| `tier` | `u8` | Оставить отдельной колонкой | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `radius` | `f32` | Оставить отдельной колонкой | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `is_undead` | `bool` | Оставить отдельной колонкой | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `is_elite` | `bool` | Оставить отдельной колонкой | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `is_hero` | `bool` | Оставить отдельной колонкой | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `hero_enrage_timer` | `f32` | Оставить отдельной колонкой | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `speed` | `f32` | Оставить отдельной колонкой | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `resistances` | `Resistances` | `flat_armor` и отдельные `physical_res, fire_res, ice_res, poison_res, holy_res` | [S05.1](DOD_SOA_ECS_EXECPLAN.md#s05-1) |
| `damage` | `f32` | Оставить отдельной колонкой | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `knockback_immune` | `bool` | Оставить отдельной колонкой | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `knockback_vel` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `attack_timer` | `f32` | Оставить отдельной колонкой | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `hero_skill_timers` | `[f32; 4]` | Четыре среза таймеров по номеру навыка и слоту | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `attack_count` | `u32` | Оставить отдельной колонкой | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `has_duplicated` | `bool` | Оставить отдельной колонкой | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `owner_hero_id` | `Option<usize>` | `present` и ID героя, проверить поколение при обращении | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |
| `last_hit_boss_id` | `Option<u8>` | `present` и ID игрока, проверяемый при разрешении | [S05.2](DOD_SOA_ECS_EXECPLAN.md#s05-2) |

<a id="projectiles"></a>

### Снаряды

[Объявление](../src/ecs/projectiles.rs) · 14 полей.

| Поле | Текущий тип | Целевое размещение | Шаг |
|---|---|---|---|
| `id` | `usize` | Стабильный ID, регистрация и перемещение только через S02 | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `pos` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `prev_pos` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `vel` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `damage` | `f32` | Оставить отдельной колонкой | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `damage_type` | `DamageType` | Оставить отдельной колонкой | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `armor_penetration` | `f32` | Оставить отдельной колонкой | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `lifetime` | `f32` | Оставить отдельной колонкой | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `radius` | `f32` | Оставить отдельной колонкой | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `pierce` | `u8` | Оставить отдельной колонкой | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `faction` | `Faction` | Оставить отдельной колонкой | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `owner_boss_id` | `Option<u8>` | `present` и ID игрока, проверяемый при разрешении | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `source_weapon` | `Option<WeaponType>` | `present` и тег исходной формы | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |
| `homing_strength` | `f32` | Оставить отдельной колонкой | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) |

<a id="gems"></a>

### Кристаллы

[Объявление](../src/ecs/gems.rs) · 4 полей.

| Поле | Текущий тип | Целевое размещение | Шаг |
|---|---|---|---|
| `id` | `usize` | Стабильный ID, регистрация и перемещение только через S02 | [S06.2](DOD_SOA_ECS_EXECPLAN.md#s06-2) |
| `pos` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S06.2](DOD_SOA_ECS_EXECPLAN.md#s06-2) |
| `xp_value` | `f32` | Оставить отдельной колонкой | [S06.2](DOD_SOA_ECS_EXECPLAN.md#s06-2) |
| `is_magnet` | `bool` | Оставить отдельной колонкой | [S06.2](DOD_SOA_ECS_EXECPLAN.md#s06-2) |

<a id="structures"></a>

### Строения

[Объявление](../src/ecs/structures.rs) · 13 полей.

| Поле | Текущий тип | Целевое размещение | Шаг |
|---|---|---|---|
| `id` | `usize` | Стабильный ID, регистрация и перемещение только через S02 | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| `pos` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| `faction` | `Faction` | Оставить отдельной колонкой | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| `radius` | `f32` | Оставить отдельной колонкой | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| `structure_type` | `u8` | Оставить отдельной колонкой | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| `pulse_timer` | `f32` | Оставить отдельной колонкой | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| `spawn_timer` | `f32` | Оставить отдельной колонкой | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| `lifetime` | `f32` | Оставить отдельной колонкой | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| `max_lifetime` | `f32` | Оставить отдельной колонкой | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| `is_active` | `bool` | Оставить отдельной колонкой | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| `state_timer` | `f32` | Оставить отдельной колонкой | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| `health` | `Health` | `current` и `max` | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |
| `resistances` | `Resistances` | `flat_armor` и отдельные `physical_res, fire_res, ice_res, poison_res, holy_res` | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) |

<a id="acid_pools"></a>

### Кислотные лужи

[Объявление](../src/ecs/acid_pools.rs) · 8 полей.

| Поле | Текущий тип | Целевое размещение | Шаг |
|---|---|---|---|
| `id` | `usize` | Стабильный ID, регистрация и перемещение только через S02 | [S06.4](DOD_SOA_ECS_EXECPLAN.md#s06-4) |
| `pos` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S06.4](DOD_SOA_ECS_EXECPLAN.md#s06-4) |
| `radius` | `f32` | Оставить отдельной колонкой | [S06.4](DOD_SOA_ECS_EXECPLAN.md#s06-4) |
| `lifetime` | `f32` | Оставить отдельной колонкой | [S06.4](DOD_SOA_ECS_EXECPLAN.md#s06-4) |
| `dps` | `f32` | Оставить отдельной колонкой | [S06.4](DOD_SOA_ECS_EXECPLAN.md#s06-4) |
| `corrosive` | `bool` | Оставить отдельной колонкой | [S06.4](DOD_SOA_ECS_EXECPLAN.md#s06-4) |
| `is_director_source` | `bool` | Оставить отдельной колонкой | [S06.4](DOD_SOA_ECS_EXECPLAN.md#s06-4) |
| `owner_boss_id` | `Option<u8>` | `present` и ID игрока, проверяемый при разрешении | [S06.4](DOD_SOA_ECS_EXECPLAN.md#s06-4) |

<a id="black_holes"></a>

### Чёрные дыры

[Объявление](../src/ecs/black_holes.rs) · 10 полей.

| Поле | Текущий тип | Целевое размещение | Шаг |
|---|---|---|---|
| `id` | `usize` | Стабильный ID, регистрация и перемещение только через S02 | [S06.5](DOD_SOA_ECS_EXECPLAN.md#s06-5) |
| `owner_id` | `usize` | ID владельца, разрешать через индекс мобов | [S06.5](DOD_SOA_ECS_EXECPLAN.md#s06-5) |
| `center_pos` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S06.5](DOD_SOA_ECS_EXECPLAN.md#s06-5) |
| `radius` | `f32` | Оставить отдельной колонкой | [S06.5](DOD_SOA_ECS_EXECPLAN.md#s06-5) |
| `orbit_angle` | `f32` | Оставить отдельной колонкой | [S06.5](DOD_SOA_ECS_EXECPLAN.md#s06-5) |
| `orbit_dist` | `f32` | Оставить отдельной колонкой | [S06.5](DOD_SOA_ECS_EXECPLAN.md#s06-5) |
| `orbit_speed` | `f32` | Оставить отдельной колонкой | [S06.5](DOD_SOA_ECS_EXECPLAN.md#s06-5) |
| `duration` | `f32` | Оставить отдельной колонкой | [S06.5](DOD_SOA_ECS_EXECPLAN.md#s06-5) |
| `is_active` | `bool` | Оставить отдельной колонкой | [S06.5](DOD_SOA_ECS_EXECPLAN.md#s06-5) |
| `spin_angle` | `f32` | Оставить отдельной колонкой | [S06.5](DOD_SOA_ECS_EXECPLAN.md#s06-5) |

<a id="bosses"></a>

### Боссы

[Объявление](../src/ecs/bosses.rs) · 38 полей.

| Поле | Текущий тип | Целевое размещение | Шаг |
|---|---|---|---|
| `id` | `PlayerId` | Стабильный ID, регистрация и перемещение только через S02 | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_pos` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_vel` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_facing` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_skin` | `u8` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_dash_cooldown` | `f32` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_invulnerable_timer` | `f32` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_policy_think_ticks` | `u32` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_policy_has_cached_action` | `bool` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_policy_move_dir` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_policy_move_mag` | `f32` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_policy_dash` | `bool` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_policy_dash_dir` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_policy_rest` | `bool` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_still_time` | `f32` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_damage_taken_timer` | `f32` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_mushroom_still_time` | `f32` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_poison_timer` | `f32` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_poison_dps` | `f32` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `blade_squall_angle` | `f32` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `light_bastion_angle` | `f32` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `death_ray_active` | `Option<(Vec2, Vec2, f32)>` | `active, start_x, start_y, end_x, end_y, remaining` | [S07.2](DOD_SOA_ECS_EXECPLAN.md#s07-2) |
| `revive_progress` | `f32` | Оставить отдельной колонкой | [S07.2](DOD_SOA_ECS_EXECPLAN.md#s07-2) |
| `revive_target_id` | `Option<u8>` | `present` и ID игрока, проверяемый при разрешении | [S07.2](DOD_SOA_ECS_EXECPLAN.md#s07-2) |
| `pending_level_ups` | `usize` | Оставить отдельной колонкой | [S07.5](DOD_SOA_ECS_EXECPLAN.md#s07-5) |
| `pending_relic_choices` | `usize` | Оставить отдельной колонкой | [S07.5](DOD_SOA_ECS_EXECPLAN.md#s07-5) |
| `human_controlled` | `bool` | Оставить отдельной колонкой | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `perk_offer_id` | `u64` | Оставить отдельной колонкой | [S07.5](DOD_SOA_ECS_EXECPLAN.md#s07-5) |
| `input_move_dir` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S07.2](DOD_SOA_ECS_EXECPLAN.md#s07-2) |
| `input_aim_dir` | `Vec2` | `x` и `y`, восстановление вектора только в выражении | [S07.2](DOD_SOA_ECS_EXECPLAN.md#s07-2) |
| `input_dash_pressed` | `bool` | Оставить отдельной колонкой | [S07.2](DOD_SOA_ECS_EXECPLAN.md#s07-2) |
| `accepted_remote_dash` | `Option<crate::ecs::systems::tick::AcceptedRemoteDash>` | `present, action_id, move_x, move_y, aim_x, aim_y, dash` | [S07.2](DOD_SOA_ECS_EXECPLAN.md#s07-2) |
| `boss_name` | `String` | ID строки в пуле UTF-8, смещение и длина в индексе | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_health` | `Health` | `current` и `max` | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_resistances` | `Resistances` | `flat_armor` и отдельные `physical_res, fire_res, ice_res, poison_res, holy_res` | [S07.1](DOD_SOA_ECS_EXECPLAN.md#s07-1) |
| `boss_inventory` | `BossInventory` | [Прогрессия, слоты, статистика, таймеры](#nested) | [S07.3](DOD_SOA_ECS_EXECPLAN.md#s07-3) |
| `level_up_options` | `Option<Vec<crate::ecs::components::inventory::PerkChoice>>` | `present, offset, count` и [строки выбора](#nested), сохранить пустое предложение | [S07.5](DOD_SOA_ECS_EXECPLAN.md#s07-5) |
| `waypoints` | `VecDeque<Vec2>` | `offset, capacity, head, count` и дочерние `owner, ordinal, x, y`, непрерывный пул с диапазонами | [S07.2](DOD_SOA_ECS_EXECPLAN.md#s07-2) |

<a id="directors"></a>

### Директоры

[Объявление](../src/ecs/directors.rs) · 19 полей.

| Поле | Текущий тип | Целевое размещение | Шаг |
|---|---|---|---|
| `id` | `u8` | Стабильный ID, регистрация и перемещение только через S02 | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `points` | `f32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `income_rate` | `f32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `total_points_spent` | `f32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `income_timer` | `f32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `squad_cooldowns` | `[f32; 16]` | 16 срезов по тирам 1…16, внутри среза индекс Директора | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `altar_cooldown` | `f32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `altar_max_cooldown` | `f32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `altar_tier_cooldowns` | `[f32; 15]` | 15 срезов по тирам 2…16, первый тир хранится отдельно | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `wall_cooldown` | `f32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `wall_max_cooldown` | `f32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `time_since_last_spawn` | `f32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `total_mobs_spawned` | `usize` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `mob_page` | `u8` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `grade_fury` | `u32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `grade_carapace` | `u32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `grade_pestilence` | `u32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `hero_cooldown` | `f32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |
| `hero_max_cooldown` | `f32` | Оставить отдельной колонкой | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) |

<a id="nested"></a>

## Данные ниже верхнего уровня

Исходные [компоненты боя](../src/ecs/components/combat.rs#L238) и [компоненты инвентаря](../src/ecs/components/inventory.rs#L133). Списки получены из объявлений, включая закрытые поля и `serde(skip)`. Префиксы `type_recent` и `type_total` раскрываются независимо. Колонки с одинаковым именем в разных подтаблицах не объединять.

| Вложенный тип | Полей | Отдельные листы или дочерняя связь | Шаг |
|---|---:|---|---|
| `StatusEffects` | 10 | `burn_timer`, `burn_dps`, `burn_boss_id` (наличие и значение), `burned_this_tick`, `slow_timer`, `slow_factor`, `poison_timer`, `poison_dps`, `poison_boss_id` (наличие и значение), `freeze_timer` | [S05.1](DOD_SOA_ECS_EXECPLAN.md#s05-1) |
| `BossInventory` | 17 | `weapons` → `Vec<WeaponSlot>` ниже, `passives` → `Vec<PassiveSlot>` ниже, `level`, `current_xp`, `xp_to_next_level`, `magnet_radius`, `melee_damage_recent`, `ranged_damage_recent`, `damage_stats` → `BossDamageStats` ниже, `last_chosen_perk` (наличие и значение через ID текста), `perk_announcement_timer`, `has_used_phylactery_revive`, `bonus_move_speed_multiplier`, `astral_cloak_charges`, `astral_cloak_timer`, `infinite_dilation_timer`, `scriptures_orbit_angle` | [S07.3](DOD_SOA_ECS_EXECPLAN.md#s07-3) |
| `BossDamageStats` | 12 | `melee_recent`, `ranged_recent`, `hazard_recent`, `type_recent` → `DamageTypeBreakdown` ниже, `melee_total`, `ranged_total`, `hazard_total`, `type_total` → `DamageTypeBreakdown` ниже, `melee_hits_count`, `ranged_hits_count`, `hazard_hits_count`, `full_health_lethal_hits` | [S07.3](DOD_SOA_ECS_EXECPLAN.md#s07-3) |
| `DamageTypeBreakdown` | 6 | `physical`, `fire`, `ice`, `poison`, `holy`, `true_damage` | [S07.3](DOD_SOA_ECS_EXECPLAN.md#s07-3) |
| `WeaponSlot` | 8 | `kind`, `level`, `cooldown_timer`, `base_cooldown`, `damage`, `is_evolved`, `limit_break_level`, `bonus_projectiles` | [S07.4](DOD_SOA_ECS_EXECPLAN.md#s07-4) |
| `PassiveSlot` | 2 | `kind`, `level` | [S07.4](DOD_SOA_ECS_EXECPLAN.md#s07-4) |
| `DamagePacket` | 6 | `source_id` (наличие и значение), `owner_boss_id` (наличие и значение), `target` → тег, индекс и ID по типу цели, `amount`, `damage_type`, `armor_penetration` | [S04.2](DOD_SOA_ECS_EXECPLAN.md#s04-2) |

**Варианты выбора.** Для `UpgradeWeapon` и `UpgradePassive` записать тег и ID предмета. Для `EvolveWeapon` записать `from` и `to`. Для `LimitBreakDamage/Cooldown/Projectiles` сохранить `weapon_idx` и ссылку на имя. Для `LimitBreakTitanVigor/AdaptiveArmor/PredatorSpeed` достаточно тега. Во всех вариантах сохранять идентификатор предложения и исходный номер карточки. Для дочерних наборов проверить, что диапазоны не пересекаются, сумма длин равна числу активных строк и перестановка владельцев не меняет порядок предметов.

<a id="files"></a>

## Рабочие входы Rust и Cargo

В столбце «ECS‑5» указано сравнение с `scratch/audit-closeout-20261211/identity.json`. Совпадение SHA одного файла не означает, что неизменен весь вызываемый путь. Короткий SHA служит для навигации, полный отпечаток следующей командой считается по фактическим байтам, включая новые исходники вне индекса Git. Для будущих новых пакетов расширить выборку S01.

```powershell
@'
from pathlib import Path
import hashlib, json
paths = [p for d in ("src", "sim") for p in Path(d).rglob("*.rs")]
paths += [Path(p) for p in ("Cargo.toml", "sim/Cargo.toml", "Cargo.lock")]
files = {p.as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}
data = json.dumps(files, sort_keys=True, separators=(",", ":")).encode()
print(len(files), hashlib.sha256(data).hexdigest())
'@ | python -B -
```

Итог на дату описи — 172 входа, `a08fedfcde5bd2323acdf2fc351dbbe9c05111c380713847e74eb681270cf077`. Совпали 88, изменились 46, добавились 38, пропавших нет.

### Пакеты, входы и интеграционные тесты · 24

| Файл | Задания | ECS‑5 | SHA‑256, первые 12 |
|---|---|---|---|
| [Cargo.lock](../Cargo.lock) | [S01.3](DOD_SOA_ECS_EXECPLAN.md#s01-3), [S13.6](DOD_SOA_ECS_EXECPLAN.md#s13-6) | совпал | `c9feb3683c4c` |
| [Cargo.toml](../Cargo.toml) | [S01.3](DOD_SOA_ECS_EXECPLAN.md#s01-3), [S13.6](DOD_SOA_ECS_EXECPLAN.md#s13-6) | изменён | `33dc0fd1a97f` |
| [sim/Cargo.toml](../sim/Cargo.toml) | [S01.3](DOD_SOA_ECS_EXECPLAN.md#s01-3), [S13.6](DOD_SOA_ECS_EXECPLAN.md#s13-6) | совпал | `df98627aa09c` |
| [sim/headless.rs](../sim/headless.rs) | [S03.2](DOD_SOA_ECS_EXECPLAN.md#s03-2), [S13.2](DOD_SOA_ECS_EXECPLAN.md#s13-2) | совпал | `73b0297223d3` |
| [sim/tests/entity_lifecycle.rs](../sim/tests/entity_lifecycle.rs) | [S06.6](DOD_SOA_ECS_EXECPLAN.md#s06-6), [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) | совпал | `e5c68c106de2` |
| [sim/tests/projectile_lifecycle.rs](../sim/tests/projectile_lifecycle.rs) | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1), [S09.4](DOD_SOA_ECS_EXECPLAN.md#s09-4) | новый | `e24387c037f9` |
| [sim/tests/replication_v1_interest.rs](../sim/tests/replication_v1_interest.rs) | [S10.3](DOD_SOA_ECS_EXECPLAN.md#s10-3) | новый | `35acad128d14` |
| [sim/tests/shift_summon.rs](../sim/tests/shift_summon.rs) | [S08.2](DOD_SOA_ECS_EXECPLAN.md#s08-2) | новый | `b57f72fbeb24` |
| [sim/tests/table_spatial_epoch.rs](../sim/tests/table_spatial_epoch.rs) | [S05.3](DOD_SOA_ECS_EXECPLAN.md#s05-3) | новый | `136bd3647f3d` |
| [src/allocation_profile.rs](../src/allocation_profile.rs) | [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `89cb54e13d6f` |
| [src/atelier_tests.rs](../src/atelier_tests.rs) | [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | новый | `975f75d4825a` |
| [src/audio.rs](../src/audio.rs) | [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | изменён | `cdf1179ea5d4` |
| [src/authority.rs](../src/authority.rs) | [S03.3](DOD_SOA_ECS_EXECPLAN.md#s03-3), [S08.2](DOD_SOA_ECS_EXECPLAN.md#s08-2) | изменён | `38f394ee2b6e` |
| [src/balance_audit.rs](../src/balance_audit.rs) | [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `bedfb0ba1296` |
| [src/bench.rs](../src/bench.rs) | [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `b30fa905e873` |
| [src/camera_input.rs](../src/camera_input.rs) | [S11.1](DOD_SOA_ECS_EXECPLAN.md#s11-1) | новый | `35e7cac3b2c1` |
| [src/cli.rs](../src/cli.rs) | [S13.2](DOD_SOA_ECS_EXECPLAN.md#s13-2) | совпал | `f9efab50fb5e` |
| [src/main.rs](../src/main.rs) | [S03.3](DOD_SOA_ECS_EXECPLAN.md#s03-3), [S11.1](DOD_SOA_ECS_EXECPLAN.md#s11-1), [S13.6](DOD_SOA_ECS_EXECPLAN.md#s13-6) | изменён | `d26e60fb7dcf` |
| [src/play_scene.rs](../src/play_scene.rs) | [S03.2](DOD_SOA_ECS_EXECPLAN.md#s03-2), [S11.1](DOD_SOA_ECS_EXECPLAN.md#s11-1) | совпал | `003ace4a745b` |
| [src/presentation.rs](../src/presentation.rs) | [S04.5](DOD_SOA_ECS_EXECPLAN.md#s04-5) | изменён | `81edfbb2c1da` |
| [src/replay.rs](../src/replay.rs) | [S13.1](DOD_SOA_ECS_EXECPLAN.md#s13-1) | совпал | `b6349c697caa` |
| [src/replay_fixture.rs](../src/replay_fixture.rs) | [S00.3](DOD_SOA_ECS_EXECPLAN.md#s00-3), [S13.1](DOD_SOA_ECS_EXECPLAN.md#s13-1) | совпал | `4894850a149f` |
| [src/simulation_lib.rs](../src/simulation_lib.rs) | [S01.3](DOD_SOA_ECS_EXECPLAN.md#s01-3), [S03.1](DOD_SOA_ECS_EXECPLAN.md#s03-1) | совпал | `309454f1ad1d` |
| [src/window_presentation.rs](../src/window_presentation.rs) | [S11.2](DOD_SOA_ECS_EXECPLAN.md#s11-2), [S11.3](DOD_SOA_ECS_EXECPLAN.md#s11-3) | изменён | `fa678bbf5280` |

### Ядро · 8

| Файл | Задания | ECS‑5 | SHA‑256, первые 12 |
|---|---|---|---|
| [src/core/atomic_file.rs](../src/core/atomic_file.rs) | [S12.6](DOD_SOA_ECS_EXECPLAN.md#s12-6) | совпал | `5d3ad7afa0a2` |
| [src/core/blue_noise.rs](../src/core/blue_noise.rs) | [S08.1](DOD_SOA_ECS_EXECPLAN.md#s08-1) | совпал | `c15da7659629` |
| [src/core/crowd.rs](../src/core/crowd.rs) | [S05.5](DOD_SOA_ECS_EXECPLAN.md#s05-5) | изменён | `32340f2cb762` |
| [src/core/math.rs](../src/core/math.rs) | [S05.5](DOD_SOA_ECS_EXECPLAN.md#s05-5), [S08.4](DOD_SOA_ECS_EXECPLAN.md#s08-4) | совпал | `90a962c0e929` |
| [src/core/mod.rs](../src/core/mod.rs) | [S03.1](DOD_SOA_ECS_EXECPLAN.md#s03-1) | совпал | `71db0ddf44a3` |
| [src/core/random.rs](../src/core/random.rs) | [S03.4](DOD_SOA_ECS_EXECPLAN.md#s03-4) | совпал | `88e116a3d96c` |
| [src/core/spatial_grid.rs](../src/core/spatial_grid.rs) | [S05.3](DOD_SOA_ECS_EXECPLAN.md#s05-3), [S05.4](DOD_SOA_ECS_EXECPLAN.md#s05-4) | совпал | `2f9abeb0c6d9` |
| [src/core/time.rs](../src/core/time.rs) | [S03.5](DOD_SOA_ECS_EXECPLAN.md#s03-5) | изменён | `0a980ec843af` |

### Контент · 6

| Файл | Задания | ECS‑5 | SHA‑256, первые 12 |
|---|---|---|---|
| [src/content/mobs.rs](../src/content/mobs.rs) | [S08.1](DOD_SOA_ECS_EXECPLAN.md#s08-1) | изменён | `17575e2e2f1b` |
| [src/content/mod.rs](../src/content/mod.rs) | [S08.1](DOD_SOA_ECS_EXECPLAN.md#s08-1) | совпал | `2466ac94a94b` |
| [src/content/passives.rs](../src/content/passives.rs) | [S08.1](DOD_SOA_ECS_EXECPLAN.md#s08-1) | совпал | `92bf8d9996b1` |
| [src/content/structures.rs](../src/content/structures.rs) | [S08.1](DOD_SOA_ECS_EXECPLAN.md#s08-1), [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) | изменён | `13b01a79a772` |
| [src/content/structures/placement_contract.rs](../src/content/structures/placement_contract.rs) | [S08.1](DOD_SOA_ECS_EXECPLAN.md#s08-1), [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) | новый | `0cb2f7681cea` |
| [src/content/weapons.rs](../src/content/weapons.rs) | [S08.1](DOD_SOA_ECS_EXECPLAN.md#s08-1) | совпал | `770645b54e0d` |

### Сущности и системы · 31

| Файл | Задания | ECS‑5 | SHA‑256, первые 12 |
|---|---|---|---|
| [src/ecs/acid_pools.rs](../src/ecs/acid_pools.rs) | [S06.4](DOD_SOA_ECS_EXECPLAN.md#s06-4) | совпал | `6dd50b2da36c` |
| [src/ecs/black_holes.rs](../src/ecs/black_holes.rs) | [S06.5](DOD_SOA_ECS_EXECPLAN.md#s06-5) | совпал | `bc39bc0b039a` |
| [src/ecs/bosses.rs](../src/ecs/bosses.rs) | [S07](DOD_SOA_ECS_EXECPLAN.md#s07) | совпал | `e1f772695638` |
| [src/ecs/components/combat.rs](../src/ecs/components/combat.rs) | [S04.2](DOD_SOA_ECS_EXECPLAN.md#s04-2), [S05.1](DOD_SOA_ECS_EXECPLAN.md#s05-1) | совпал | `dee80ece2e4c` |
| [src/ecs/components/inventory.rs](../src/ecs/components/inventory.rs) | [S07.3](DOD_SOA_ECS_EXECPLAN.md#s07-3), [S07.4](DOD_SOA_ECS_EXECPLAN.md#s07-4), [S07.5](DOD_SOA_ECS_EXECPLAN.md#s07-5) | совпал | `a7b0100968db` |
| [src/ecs/components/mod.rs](../src/ecs/components/mod.rs) | [S02.1](DOD_SOA_ECS_EXECPLAN.md#s02-1) | совпал | `e8bb8ba44e12` |
| [src/ecs/components/tags.rs](../src/ecs/components/tags.rs) | [S02.4](DOD_SOA_ECS_EXECPLAN.md#s02-4) | совпал | `23cfcd6a4d5d` |
| [src/ecs/components/transform.rs](../src/ecs/components/transform.rs) | [S02.4](DOD_SOA_ECS_EXECPLAN.md#s02-4) | совпал | `4872567d22a7` |
| [src/ecs/directors.rs](../src/ecs/directors.rs) | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6) | совпал | `cd3ec1a554c3` |
| [src/ecs/gems.rs](../src/ecs/gems.rs) | [S06.2](DOD_SOA_ECS_EXECPLAN.md#s06-2) | изменён | `2eb0660af488` |
| [src/ecs/mobs.rs](../src/ecs/mobs.rs) | [S05](DOD_SOA_ECS_EXECPLAN.md#s05) | изменён | `c1b982101768` |
| [src/ecs/mod.rs](../src/ecs/mod.rs) | [S02.1](DOD_SOA_ECS_EXECPLAN.md#s02-1) | совпал | `03681a760749` |
| [src/ecs/projectiles.rs](../src/ecs/projectiles.rs) | [S06.1](DOD_SOA_ECS_EXECPLAN.md#s06-1) | совпал | `2b0e59ad1947` |
| [src/ecs/structures.rs](../src/ecs/structures.rs) | [S06.3](DOD_SOA_ECS_EXECPLAN.md#s06-3) | изменён | `fd4d1b4b245f` |
| [src/ecs/systems/arena.rs](../src/ecs/systems/arena.rs) | [S08.4](DOD_SOA_ECS_EXECPLAN.md#s08-4) | новый | `7d83e8c692a2` |
| [src/ecs/systems/arena/tests.rs](../src/ecs/systems/arena/tests.rs) | [S08.4](DOD_SOA_ECS_EXECPLAN.md#s08-4) | новый | `6f840382d09e` |
| [src/ecs/systems/boss_ai.rs](../src/ecs/systems/boss_ai.rs) | [S07.5](DOD_SOA_ECS_EXECPLAN.md#s07-5), [S08.5](DOD_SOA_ECS_EXECPLAN.md#s08-5) | изменён | `09ec6bd8ae29` |
| [src/ecs/systems/combat.rs](../src/ecs/systems/combat.rs) | [S04.4](DOD_SOA_ECS_EXECPLAN.md#s04-4), [S09](DOD_SOA_ECS_EXECPLAN.md#s09) | изменён | `a08aaa17cea9` |
| [src/ecs/systems/combat/gem_merge_tests.rs](../src/ecs/systems/combat/gem_merge_tests.rs) | [S09.8](DOD_SOA_ECS_EXECPLAN.md#s09-8) | новый | `d955b96afad3` |
| [src/ecs/systems/combat/structure_death_contract.rs](../src/ecs/systems/combat/structure_death_contract.rs) | [S09.7](DOD_SOA_ECS_EXECPLAN.md#s09-7) | новый | `88631d53a9c7` |
| [src/ecs/systems/coop.rs](../src/ecs/systems/coop.rs) | [S08.8](DOD_SOA_ECS_EXECPLAN.md#s08-8), [S09.9](DOD_SOA_ECS_EXECPLAN.md#s09-9) | изменён | `aff3eff279f0` |
| [src/ecs/systems/coop/soul_link_tests.rs](../src/ecs/systems/coop/soul_link_tests.rs) | [S08.8](DOD_SOA_ECS_EXECPLAN.md#s08-8), [S09.9](DOD_SOA_ECS_EXECPLAN.md#s09-9) | новый | `1402b04c1f09` |
| [src/ecs/systems/director.rs](../src/ecs/systems/director.rs) | [S07.6](DOD_SOA_ECS_EXECPLAN.md#s07-6), [S08.2](DOD_SOA_ECS_EXECPLAN.md#s08-2) | изменён | `bacd4361e8e4` |
| [src/ecs/systems/meditation.rs](../src/ecs/systems/meditation.rs) | [S08.6](DOD_SOA_ECS_EXECPLAN.md#s08-6) | изменён | `4f17bddc9970` |
| [src/ecs/systems/mod.rs](../src/ecs/systems/mod.rs) | [S03.5](DOD_SOA_ECS_EXECPLAN.md#s03-5) | изменён | `d8c2dd51a1f9` |
| [src/ecs/systems/movement.rs](../src/ecs/systems/movement.rs) | [S05.5](DOD_SOA_ECS_EXECPLAN.md#s05-5), [S08.9](DOD_SOA_ECS_EXECPLAN.md#s08-9) | изменён | `4abdb73b29f1` |
| [src/ecs/systems/skills.rs](../src/ecs/systems/skills.rs) | [S04.3](DOD_SOA_ECS_EXECPLAN.md#s04-3), [S08.6](DOD_SOA_ECS_EXECPLAN.md#s08-6), [S08.7](DOD_SOA_ECS_EXECPLAN.md#s08-7), [S08.8](DOD_SOA_ECS_EXECPLAN.md#s08-8) | изменён | `1f81a4d45a1f` |
| [src/ecs/systems/skills/ranged_tests.rs](../src/ecs/systems/skills/ranged_tests.rs) | [S04.3](DOD_SOA_ECS_EXECPLAN.md#s04-3), [S08.6](DOD_SOA_ECS_EXECPLAN.md#s08-6), [S08.7](DOD_SOA_ECS_EXECPLAN.md#s08-7), [S08.8](DOD_SOA_ECS_EXECPLAN.md#s08-8) | новый | `dde3bf962890` |
| [src/ecs/systems/tick.rs](../src/ecs/systems/tick.rs) | [S03.5](DOD_SOA_ECS_EXECPLAN.md#s03-5), [S03.6](DOD_SOA_ECS_EXECPLAN.md#s03-6) | совпал | `680bd2d1e18e` |
| [src/ecs/table.rs](../src/ecs/table.rs) | [S02.4](DOD_SOA_ECS_EXECPLAN.md#s02-4), [S02.5](DOD_SOA_ECS_EXECPLAN.md#s02-5), [S02.6](DOD_SOA_ECS_EXECPLAN.md#s02-6) | изменён | `52aad192a7e3` |
| [src/ecs/world.rs](../src/ecs/world.rs) | [S02.3](DOD_SOA_ECS_EXECPLAN.md#s02-3), [S03.1](DOD_SOA_ECS_EXECPLAN.md#s03-1), [S04.1](DOD_SOA_ECS_EXECPLAN.md#s04-1) | изменён | `8d5c42f4afde` |

### ИИ и обучение · 17

| Файл | Задания | ECS‑5 | SHA‑256, первые 12 |
|---|---|---|---|
| [src/ai/checkpoint.rs](../src/ai/checkpoint.rs) | [S12.3](DOD_SOA_ECS_EXECPLAN.md#s12-3), [S12.6](DOD_SOA_ECS_EXECPLAN.md#s12-6) | совпал | `f011da4f26fe` |
| [src/ai/fitness_audit.rs](../src/ai/fitness_audit.rs) | [S12.5](DOD_SOA_ECS_EXECPLAN.md#s12-5) | совпал | `ebf08421c2d6` |
| [src/ai/fitness_audit_pairs.rs](../src/ai/fitness_audit_pairs.rs) | [S12.5](DOD_SOA_ECS_EXECPLAN.md#s12-5) | совпал | `f78b93819e32` |
| [src/ai/fitness_audit_panel.rs](../src/ai/fitness_audit_panel.rs) | [S12.5](DOD_SOA_ECS_EXECPLAN.md#s12-5) | совпал | `249a835cf6ae` |
| [src/ai/flow_field.rs](../src/ai/flow_field.rs) | [S08.4](DOD_SOA_ECS_EXECPLAN.md#s08-4) | совпал | `66a3ba7eae48` |
| [src/ai/league.rs](../src/ai/league.rs) | [S12.3](DOD_SOA_ECS_EXECPLAN.md#s12-3), [S12.5](DOD_SOA_ECS_EXECPLAN.md#s12-5) | совпал | `732b2179bb1f` |
| [src/ai/mod.rs](../src/ai/mod.rs) | [S12.1](DOD_SOA_ECS_EXECPLAN.md#s12-1), [S12.6](DOD_SOA_ECS_EXECPLAN.md#s12-6) | совпал | `7b82f6759943` |
| [src/ai/models.rs](../src/ai/models.rs) | [S12.1](DOD_SOA_ECS_EXECPLAN.md#s12-1), [S12.6](DOD_SOA_ECS_EXECPLAN.md#s12-6) | совпал | `a559353570e7` |
| [src/ai/neural_net.rs](../src/ai/neural_net.rs) | [S12.1](DOD_SOA_ECS_EXECPLAN.md#s12-1) | совпал | `8d230ec7a4c1` |
| [src/ai/pathing.rs](../src/ai/pathing.rs) | [S08.4](DOD_SOA_ECS_EXECPLAN.md#s08-4) | изменён | `9b7e911a4e54` |
| [src/ai/sensor_ablation.rs](../src/ai/sensor_ablation.rs) | [S12.5](DOD_SOA_ECS_EXECPLAN.md#s12-5) | совпал | `4c95b64c686e` |
| [src/ai/sensor_ablation_features.rs](../src/ai/sensor_ablation_features.rs) | [S12.5](DOD_SOA_ECS_EXECPLAN.md#s12-5) | изменён | `c24a9e418929` |
| [src/ai/sensor_audit.rs](../src/ai/sensor_audit.rs) | [S12.5](DOD_SOA_ECS_EXECPLAN.md#s12-5) | совпал | `c545c686c11b` |
| [src/ai/sensors.rs](../src/ai/sensors.rs) | [S08.3](DOD_SOA_ECS_EXECPLAN.md#s08-3), [S12.5](DOD_SOA_ECS_EXECPLAN.md#s12-5) | изменён | `6c8d88eef580` |
| [src/ai/simulation.rs](../src/ai/simulation.rs) | [S03.2](DOD_SOA_ECS_EXECPLAN.md#s03-2), [S08.2](DOD_SOA_ECS_EXECPLAN.md#s08-2), [S12.4](DOD_SOA_ECS_EXECPLAN.md#s12-4), [S13.2](DOD_SOA_ECS_EXECPLAN.md#s13-2) | изменён | `6d1e29a453de` |
| [src/ai/trainer.rs](../src/ai/trainer.rs) | [S12.2](DOD_SOA_ECS_EXECPLAN.md#s12-2), [S12.3](DOD_SOA_ECS_EXECPLAN.md#s12-3), [S12.4](DOD_SOA_ECS_EXECPLAN.md#s12-4), [S12.7](DOD_SOA_ECS_EXECPLAN.md#s12-7) | совпал | `aa93c3e52272` |
| [src/ai/training_journal.rs](../src/ai/training_journal.rs) | [S12.3](DOD_SOA_ECS_EXECPLAN.md#s12-3), [S12.6](DOD_SOA_ECS_EXECPLAN.md#s12-6) | совпал | `74fde23e9116` |

### Протокол · 3

| Файл | Задания | ECS‑5 | SHA‑256, первые 12 |
|---|---|---|---|
| [src/protocol/commands.rs](../src/protocol/commands.rs) | [S03.3](DOD_SOA_ECS_EXECPLAN.md#s03-3), [S10.2](DOD_SOA_ECS_EXECPLAN.md#s10-2) | совпал | `b0bfaa5edd32` |
| [src/protocol/events.rs](../src/protocol/events.rs) | [S04.5](DOD_SOA_ECS_EXECPLAN.md#s04-5) | совпал | `ec4a08c2befe` |
| [src/protocol/mod.rs](../src/protocol/mod.rs) | [S10.1](DOD_SOA_ECS_EXECPLAN.md#s10-1) | совпал | `a4a9cc7a6d7c` |

### Сеть · 28

| Файл | Задания | ECS‑5 | SHA‑256, первые 12 |
|---|---|---|---|
| [src/network/acceptance.rs](../src/network/acceptance.rs) | [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7), [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `58a26568e39c` |
| [src/network/acceptance_v5.rs](../src/network/acceptance_v5.rs) | [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7), [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `88650ccc9e62` |
| [src/network/client_effects.rs](../src/network/client_effects.rs) | [S10.6](DOD_SOA_ECS_EXECPLAN.md#s10-6), [S11.2](DOD_SOA_ECS_EXECPLAN.md#s11-2) | совпал | `ba8cffe95e51` |
| [src/network/client_projection.rs](../src/network/client_projection.rs) | [S10.6](DOD_SOA_ECS_EXECPLAN.md#s10-6) | изменён | `f9501dffdf5e` |
| [src/network/client_projection/narrow_track_tests.rs](../src/network/client_projection/narrow_track_tests.rs) | [S10.6](DOD_SOA_ECS_EXECPLAN.md#s10-6) | новый | `89c564851ec4` |
| [src/network/datagram_limit_tests.rs](../src/network/datagram_limit_tests.rs) | [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7), [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `b8f5a279fc37` |
| [src/network/diagnostics.rs](../src/network/diagnostics.rs) | [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7) | совпал | `807c5c30512d` |
| [src/network/driver.rs](../src/network/driver.rs) | [S10.2](DOD_SOA_ECS_EXECPLAN.md#s10-2), [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7) | совпал | `4d8d65a7bf53` |
| [src/network/frame_timing.rs](../src/network/frame_timing.rs) | [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7) | совпал | `11f57efe7495` |
| [src/network/iroh_link.rs](../src/network/iroh_link.rs) | [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7) | совпал | `1df6896c256f` |
| [src/network/mod.rs](../src/network/mod.rs) | [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7) | изменён | `7704247112d4` |
| [src/network/n1_wire_contract.rs](../src/network/n1_wire_contract.rs) | [S10.1](DOD_SOA_ECS_EXECPLAN.md#s10-1), [S10.5](DOD_SOA_ECS_EXECPLAN.md#s10-5) | новый | `362baaa100b9` |
| [src/network/ordered_action_audit.rs](../src/network/ordered_action_audit.rs) | [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7), [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `a7f16da089c3` |
| [src/network/ordered_action_link.rs](../src/network/ordered_action_link.rs) | [S10.2](DOD_SOA_ECS_EXECPLAN.md#s10-2), [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7) | совпал | `6c664e1e053c` |
| [src/network/prediction_audit.rs](../src/network/prediction_audit.rs) | [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7), [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `768dfa6d7a42` |
| [src/network/queue_budget_tests.rs](../src/network/queue_budget_tests.rs) | [S10.2](DOD_SOA_ECS_EXECPLAN.md#s10-2), [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7) | совпал | `5740f6b65aca` |
| [src/network/reconnect_tests.rs](../src/network/reconnect_tests.rs) | [S10.2](DOD_SOA_ECS_EXECPLAN.md#s10-2), [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7) | совпал | `de6cf1f71250` |
| [src/network/replication_audit.rs](../src/network/replication_audit.rs) | [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7), [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `5b500086517b` |
| [src/network/replication_delta_tests.rs](../src/network/replication_delta_tests.rs) | [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7), [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `fd8820c64351` |
| [src/network/session.rs](../src/network/session.rs) | [S10.2](DOD_SOA_ECS_EXECPLAN.md#s10-2), [S10.4](DOD_SOA_ECS_EXECPLAN.md#s10-4), [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7) | изменён | `9a8e738137ef` |
| [src/network/snapshot.rs](../src/network/snapshot.rs) | [S10.3](DOD_SOA_ECS_EXECPLAN.md#s10-3), [S10.4](DOD_SOA_ECS_EXECPLAN.md#s10-4) | изменён | `536d3cdc3fbd` |
| [src/network/snapshot_codec.rs](../src/network/snapshot_codec.rs) | [S10.1](DOD_SOA_ECS_EXECPLAN.md#s10-1), [S10.5](DOD_SOA_ECS_EXECPLAN.md#s10-5) | совпал | `2c3c0f2e6e8f` |
| [src/network/snapshot_guest_tests.rs](../src/network/snapshot_guest_tests.rs) | [S10.6](DOD_SOA_ECS_EXECPLAN.md#s10-6) | совпал | `63d8107a7e6c` |
| [src/network/snapshot_projection.rs](../src/network/snapshot_projection.rs) | [S10.1](DOD_SOA_ECS_EXECPLAN.md#s10-1), [S10.5](DOD_SOA_ECS_EXECPLAN.md#s10-5) | совпал | `66a7eb32c136` |
| [src/network/snapshot_v1.rs](../src/network/snapshot_v1.rs) | [S10.1](DOD_SOA_ECS_EXECPLAN.md#s10-1), [S10.5](DOD_SOA_ECS_EXECPLAN.md#s10-5) | совпал | `660c2f3edc2b` |
| [src/network/snapshot_v1_tests.rs](../src/network/snapshot_v1_tests.rs) | [S10.1](DOD_SOA_ECS_EXECPLAN.md#s10-1), [S10.5](DOD_SOA_ECS_EXECPLAN.md#s10-5) | совпал | `2d4a055496f3` |
| [src/network/snapshot_validation.rs](../src/network/snapshot_validation.rs) | [S10.1](DOD_SOA_ECS_EXECPLAN.md#s10-1), [S10.5](DOD_SOA_ECS_EXECPLAN.md#s10-5) | совпал | `f1a4c50ec2a3` |
| [src/network/window_service.rs](../src/network/window_service.rs) | [S10.7](DOD_SOA_ECS_EXECPLAN.md#s10-7) | совпал | `a0d1a4e389e1` |

### Отрисовка · 40

| Файл | Задания | ECS‑5 | SHA‑256, первые 12 |
|---|---|---|---|
| [src/render/art_review.rs](../src/render/art_review.rs) | [S11.7](DOD_SOA_ECS_EXECPLAN.md#s11-7), [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | новый | `d53a8e9177ce` |
| [src/render/codex.rs](../src/render/codex.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | совпал | `f0aa34f1ce9e` |
| [src/render/cursor.rs](../src/render/cursor.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | совпал | `83544a45bd01` |
| [src/render/dossier.rs](../src/render/dossier.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | совпал | `bf3ad2220263` |
| [src/render/font.rs](../src/render/font.rs) | [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | совпал | `2e4de3b8750b` |
| [src/render/gl_metrics.rs](../src/render/gl_metrics.rs) | [S11.7](DOD_SOA_ECS_EXECPLAN.md#s11-7), [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `0e8bc3a7f6ab` |
| [src/render/item_dossier.rs](../src/render/item_dossier.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | совпал | `4dcae2e52974` |
| [src/render/main_menu.rs](../src/render/main_menu.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | изменён | `aea1ae4c7413` |
| [src/render/main_menu/config.rs](../src/render/main_menu/config.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | изменён | `ad6ce5735653` |
| [src/render/main_menu/packs.rs](../src/render/main_menu/packs.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | новый | `a78d9017c8b8` |
| [src/render/main_menu/theatre.rs](../src/render/main_menu/theatre.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | новый | `85b3f221e063` |
| [src/render/mob_culling.rs](../src/render/mob_culling.rs) | [S11.4](DOD_SOA_ECS_EXECPLAN.md#s11-4) | изменён | `2222e3170a15` |
| [src/render/mob_hits.rs](../src/render/mob_hits.rs) | [S11.3](DOD_SOA_ECS_EXECPLAN.md#s11-3) | новый | `b8e2b31483df` |
| [src/render/mob_hits/boss.rs](../src/render/mob_hits/boss.rs) | [S11.3](DOD_SOA_ECS_EXECPLAN.md#s11-3) | новый | `740a47970d73` |
| [src/render/mob_hits/feedback.rs](../src/render/mob_hits/feedback.rs) | [S11.3](DOD_SOA_ECS_EXECPLAN.md#s11-3) | новый | `dc21eb5b6b63` |
| [src/render/mod.rs](../src/render/mod.rs) | [S11](DOD_SOA_ECS_EXECPLAN.md#s11) | изменён | `2386ab65fa23` |
| [src/render/renderer.rs](../src/render/renderer.rs) | [S11.4](DOD_SOA_ECS_EXECPLAN.md#s11-4) | изменён | `228970ca0366` |
| [src/render/renderer/stage.rs](../src/render/renderer/stage.rs) | [S11.4](DOD_SOA_ECS_EXECPLAN.md#s11-4) | новый | `9ca626af0d8d` |
| [src/render/settings.rs](../src/render/settings.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | совпал | `c444eed02a1a` |
| [src/render/sprites.rs](../src/render/sprites.rs) | [S11.4](DOD_SOA_ECS_EXECPLAN.md#s11-4), [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | изменён | `994af043e5b9` |
| [src/render/sprites/lodges.rs](../src/render/sprites/lodges.rs) | [S11.4](DOD_SOA_ECS_EXECPLAN.md#s11-4), [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | новый | `5412cb7de5a3` |
| [src/render/sprites/paladin.rs](../src/render/sprites/paladin.rs) | [S11.4](DOD_SOA_ECS_EXECPLAN.md#s11-4), [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | новый | `2db4678f46cd` |
| [src/render/sprites/paladin/gait.rs](../src/render/sprites/paladin/gait.rs) | [S11.4](DOD_SOA_ECS_EXECPLAN.md#s11-4), [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | новый | `ebcffa97d05d` |
| [src/render/textures.rs](../src/render/textures.rs) | [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | изменён | `8c63dd7cf00b` |
| [src/render/textures/packs.rs](../src/render/textures/packs.rs) | [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | новый | `fc2a56f438a3` |
| [src/render/ui.rs](../src/render/ui.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | изменён | `14ccffb109cf` |
| [src/render/ui/boss.rs](../src/render/ui/boss.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | изменён | `58107e954276` |
| [src/render/ui/boss/data.rs](../src/render/ui/boss/data.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | совпал | `b3a7e57f46f6` |
| [src/render/ui/boss/draft.rs](../src/render/ui/boss/draft.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | совпал | `4be01c222dcb` |
| [src/render/ui/data.rs](../src/render/ui/data.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | совпал | `74288709d56e` |
| [src/render/ui/director.rs](../src/render/ui/director.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | изменён | `da6751b8c10c` |
| [src/render/ui/director/cards.rs](../src/render/ui/director/cards.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | совпал | `5ca44e59f01c` |
| [src/render/ui/director/world_hover.rs](../src/render/ui/director/world_hover.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | изменён | `caad503ad522` |
| [src/render/ui/director/world_hover/selection_contract.rs](../src/render/ui/director/world_hover/selection_contract.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | новый | `00b11af2c4e6` |
| [src/render/ui/feedback.rs](../src/render/ui/feedback.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | новый | `3f1c7b043ce2` |
| [src/render/ui/minimap.rs](../src/render/ui/minimap.rs) | [S11.4](DOD_SOA_ECS_EXECPLAN.md#s11-4), [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | изменён | `256f52f13901` |
| [src/render/ui/panels.rs](../src/render/ui/panels.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | изменён | `876d3e7a03c1` |
| [src/render/ui/shapes.rs](../src/render/ui/shapes.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | совпал | `e339725be766` |
| [src/render/ui/structures_contract.rs](../src/render/ui/structures_contract.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | новый | `6cec875607d0` |
| [src/render/ui/vitals.rs](../src/render/ui/vitals.rs) | [S11.5](DOD_SOA_ECS_EXECPLAN.md#s11-5) | новый | `31907a6be002` |

### Аудиомодули · 1

| Файл | Задания | ECS‑5 | SHA‑256, первые 12 |
|---|---|---|---|
| [src/audio/foley.rs](../src/audio/foley.rs) | [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | новый | `8cff87b2c19f` |

### Автономная QA · 7

| Файл | Задания | ECS‑5 | SHA‑256, первые 12 |
|---|---|---|---|
| [src/qa/director.rs](../src/qa/director.rs) | [S13.3](DOD_SOA_ECS_EXECPLAN.md#s13-3) | новый | `295e26ba13e8` |
| [src/qa/hud.rs](../src/qa/hud.rs) | [S13.3](DOD_SOA_ECS_EXECPLAN.md#s13-3) | новый | `9a5ce310924d` |
| [src/qa/lab.rs](../src/qa/lab.rs) | [S13.3](DOD_SOA_ECS_EXECPLAN.md#s13-3) | новый | `3217818639d7` |
| [src/qa/mod.rs](../src/qa/mod.rs) | [S13.3](DOD_SOA_ECS_EXECPLAN.md#s13-3) | новый | `c690a8f1b40e` |
| [src/qa/panel.rs](../src/qa/panel.rs) | [S13.3](DOD_SOA_ECS_EXECPLAN.md#s13-3) | новый | `02e342251954` |
| [src/qa/smoke.rs](../src/qa/smoke.rs) | [S13.3](DOD_SOA_ECS_EXECPLAN.md#s13-3) | новый | `036725dd4055` |
| [src/qa/tests.rs](../src/qa/tests.rs) | [S13.3](DOD_SOA_ECS_EXECPLAN.md#s13-3) | новый | `59e1faee8daa` |

### Стенды · 7

| Файл | Задания | ECS‑5 | SHA‑256, первые 12 |
|---|---|---|---|
| [src/bench/audit_io.rs](../src/bench/audit_io.rs) | [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | изменён | `4d97886884a8` |
| [src/bench/audit_matrix.rs](../src/bench/audit_matrix.rs) | [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `52bf4776fcca` |
| [src/bench/audit_timing.rs](../src/bench/audit_timing.rs) | [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `06860745c5c6` |
| [src/bench/audit_training.rs](../src/bench/audit_training.rs) | [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `d4a3dd31fd1b` |
| [src/bench/live_matrix.rs](../src/bench/live_matrix.rs) | [S11.7](DOD_SOA_ECS_EXECPLAN.md#s11-7), [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | изменён | `c157758a322c` |
| [src/bench/network_live.rs](../src/bench/network_live.rs) | [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `b4ec338e7446` |
| [src/bench/replication_samples.rs](../src/bench/replication_samples.rs) | [S13.4](DOD_SOA_ECS_EXECPLAN.md#s13-4) | совпал | `11a564fde350` |

<a id="tools"></a>

## Смежные инструменты и внешние границы

Входы этого списка проверять сверх 172 файлов выше. Для каждого скрипта с массовыми данными S13.5 требует описать ось набора, стадии обработки, формат вывода и проверку эквивалентности. Для запускающих оболочек достаточно проверки параметров, маршрутизации и отсутствия второго источника состояния. Вспомогательные процессы в ходе планирования не запускались.

| Вход | Задание | Что сверить |
|---|---|---|
| [scripts/Collect-Auto.cmd](../scripts/Collect-Auto.cmd) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Аргументы, режимы, граница внешних процессов |
| [scripts/Collect-Relay.cmd](../scripts/Collect-Relay.cmd) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Аргументы, режимы, граница внешних процессов |
| [scripts/Measure-Network12.ps1](../scripts/Measure-Network12.ps1) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Аргументы, режимы, граница внешних процессов |
| [scripts/Run-NetworkTrial.ps1](../scripts/Run-NetworkTrial.ps1) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Аргументы, режимы, граница внешних процессов |
| [scripts/Test-NetworkDirectOutsideTailscale.ps1](../scripts/Test-NetworkDirectOutsideTailscale.ps1) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Аргументы, режимы, граница внешних процессов |
| [scripts/Test-NetworkRouteSwitch.ps1](../scripts/Test-NetworkRouteSwitch.ps1) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Аргументы, режимы, граница внешних процессов |
| [scripts/analyze_actions12.py](../scripts/analyze_actions12.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Набор наблюдений, группировка, метрики, формат отчёта |
| [scripts/analyze_network12.py](../scripts/analyze_network12.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Набор наблюдений, группировка, метрики, формат отчёта |
| [scripts/analyze_network_acceptance.py](../scripts/analyze_network_acceptance.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Набор наблюдений, группировка, метрики, формат отчёта |
| [scripts/analyze_network_live.py](../scripts/analyze_network_live.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Набор наблюдений, группировка, метрики, формат отчёта |
| [scripts/analyze_prediction12.py](../scripts/analyze_prediction12.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Набор наблюдений, группировка, метрики, формат отчёта |
| [scripts/analyze_sensor_corpus.py](../scripts/analyze_sensor_corpus.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Набор наблюдений, группировка, метрики, формат отчёта |
| [scripts/analyze_wan_trials.py](../scripts/analyze_wan_trials.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Набор наблюдений, группировка, метрики, формат отчёта |
| [scripts/asset_output.py](../scripts/asset_output.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/atelier.py](../scripts/atelier.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/atelier.score](../scripts/atelier.score) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/build_mob_packs.py](../scripts/build_mob_packs.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/find_magic_hash.py](../scripts/find_magic_hash.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Оси поля и координаты, идентичные входы и итоги |
| [scripts/gen_flow.py](../scripts/gen_flow.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Оси поля и координаты, идентичные входы и итоги |
| [scripts/generate_bosses.py](../scripts/generate_bosses.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_eclipse.py](../scripts/generate_eclipse.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_evolutions.py](../scripts/generate_evolutions.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_horde.py](../scripts/generate_horde.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_legion.py](../scripts/generate_legion.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_lodges.cs](../scripts/generate_lodges.cs) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_missing_weapons.py](../scripts/generate_missing_weapons.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_passives.py](../scripts/generate_passives.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_sfx.py](../scripts/generate_sfx.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_structures.py](../scripts/generate_structures.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_tiles.py](../scripts/generate_tiles.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_titans.py](../scripts/generate_titans.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_vfx_ui.py](../scripts/generate_vfx_ui.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/generate_weapons.py](../scripts/generate_weapons.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/package_release.py](../scripts/package_release.py) | [S13.6](DOD_SOA_ECS_EXECPLAN.md#s13-6) | Инструментарий, конфигурации сборки и состав поставки |
| [scripts/preview_cabaret.py](../scripts/preview_cabaret.py) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Ресурсы и порядок генерации, воспроизводимость на копии |
| [scripts/push_models.ps1](../scripts/push_models.ps1) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Аргументы, режимы, граница внешних процессов |
| [scripts/syncthing.ps1](../scripts/syncthing.ps1) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Аргументы, режимы, граница внешних процессов |
| [scripts/validate_assets.py](../scripts/validate_assets.py) | [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | Идентификаторы, полная загрузка и каталог ресурсов |
| [scripts/verify_windows_package.ps1](../scripts/verify_windows_package.ps1) | [S13.6](DOD_SOA_ECS_EXECPLAN.md#s13-6) | Сборка, список входов, распаковка и запуск |
| [build_game.bat](../build_game.bat) | [S13.6](DOD_SOA_ECS_EXECPLAN.md#s13-6) | Сборка, список входов, распаковка и запуск |
| [build_game.ps1](../build_game.ps1) | [S13.6](DOD_SOA_ECS_EXECPLAN.md#s13-6) | Сборка, список входов, распаковка и запуск |
| [fix_nvidia_disk.bat](../fix_nvidia_disk.bat) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Аргументы, режимы, граница внешних процессов |
| [open_syncthing_web.bat](../open_syncthing_web.bat) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Аргументы, режимы, граница внешних процессов |
| [push_models.bat](../push_models.bat) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Аргументы, режимы, граница внешних процессов |
| [start_syncthing.bat](../start_syncthing.bat) | [S13.5](DOD_SOA_ECS_EXECPLAN.md#s13-5) | Аргументы, режимы, граница внешних процессов |
| [.github/workflows/ci.yml](../.github/workflows/ci.yml) | [S13.6](DOD_SOA_ECS_EXECPLAN.md#s13-6) | Инструментарий, конфигурации сборки и состав поставки |
| [.github/workflows/release.yml](../.github/workflows/release.yml) | [S13.6](DOD_SOA_ECS_EXECPLAN.md#s13-6) | Инструментарий, конфигурации сборки и состав поставки |
| [rust-toolchain.toml](../rust-toolchain.toml) | [S13.6](DOD_SOA_ECS_EXECPLAN.md#s13-6) | Инструментарий, конфигурации сборки и состав поставки |
| [src/network/fixtures/n1_v1_populated.hex](../src/network/fixtures/n1_v1_populated.hex) | [S10.5](DOD_SOA_ECS_EXECPLAN.md#s10-5) | Байты независимого V1 |
| [data/blue_noise_256.bin](../data/blue_noise_256.bin) | [S00.1](DOD_SOA_ECS_EXECPLAN.md#s00-1) | Хеш и числовая интерпретация встроенного массива |
| [assets/flow/v_raw.bin](../assets/flow/v_raw.bin) | [S00.1](DOD_SOA_ECS_EXECPLAN.md#s00-1) | Хеш и числовая интерпретация встроенного массива |
| [assets/mob_packs.bin](../assets/mob_packs.bin) | [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | Идентификаторы, полная загрузка и каталог ресурсов |
| [data/assets_manifest.json](../data/assets_manifest.json) | [S11.6](DOD_SOA_ECS_EXECPLAN.md#s11-6) | Идентификаторы, полная загрузка и каталог ресурсов |

Архивные материалы, данные в `scratch`, ZIP, модели, медиа и содержимое внешних зависимостей не входят в число Rust/Cargo. Для воспроизводимости S00.1 отдельно фиксирует используемые файлы по хешам. При изменении каталога входов сохранить эту опись как историческую и вести следующую версию реестра под новым хешем.


<a id="strict-ecs-progress"></a>

## Журнал выполнения строгого плана

### S00.1 · Вход A зафиксирован (14 декабря 2026, Windows)

| Проверка | Результат |
|---|---|
| Rust/Cargo | 172 входа, SHA-256 `a08fedfcde5bd2323acdf2fc351dbbe9c05111c380713847e74eb681270cf077` по методу [выше](#files). От принятого `fd3c` — 884/886 совпали; отличаются только `docs/AUDIT_CLOSEOUT_PLAN.md` и `docs/REFACTOR_EXECPLAN.md`, не игровой код. |
| Полный вход A | 1 010 входов: 902 отслеживаемых (377 изменённых), 108 новых. Манифест SHA-256 `b8b2cebdd6f5b0f047628b43bf071ce675aa2a245148bb4886c2be12b4555153`. ZIP `A-portable.zip` SHA-256 `88df64d9cc4a778ad04ee6bbc25616809ea03b3d9dbe7c14cb2854fffd402fc2`; распаковка в новый каталог и сверка всех входов, включая 667 ассетов. Зафиксированы [blue noise](../src/core/blue_noise.rs#L10), [flow field](../src/ai/flow_field.rs#L7), активная пара моделей, V1 fixture, инструменты и конфигурации. Без персональных настроек, приватных архивов, чужих журналов и `target`. |
| Исторический H | Отдельные AoS ZIP `842f2e792e479dd8c4aae2ce95cefb0c09e7bc5f4436d694f9ac6db36326746f` (712 входов) и SoA TAR `9c60706cecf6b80f357a48aaf16944f5b05af828fa7dd88a63a1f9627e7d194f` (637 входов + 2 реестра): записи проверены. Прежний ECS‑5.2 открыт; H не является игровым эталоном для A. |
| Новая нативная сборка из A | Rust/Cargo 1.99.0, `x86_64-pc-windows-msvc`. `cargo tree --locked --offline -p anti_vs_sim --all-features -e normal` без Macroquad/Bevy/Iroh/Tokio; `cargo build --locked --offline --release -p anti_vs_sim --bin anti_vs_headless -j1 -v` в отдельном пустом target. EXE SHA-256 `b06632afdad42d01815a1a01670a7fbaac678d28e22c532d7c8a8fd4fbbc4162`. |
| Штатный вход | `anti_vs_headless.exe --audit-replay headless`: 6 команд, 96 тиков, SHA-256 `b7b1956328abbe774cba8515df32e80177e3be0e612279d8fa29764130c0bdc9`, точное совпадение с современным эталоном. Пакет 226 sim-тестов и 2 ignored-селектора заново не запускались: для дополнительной тестовой сборки не хватило места без риска для резерва 1,25 ГиБ. Старые логи не выдаются за новый результат. |
| Доказательства | Локальный корень `Anti_VS-DOD-20261213/strict-ecs/a08fedfcde5bd2323acdf2fc351dbbe9c05111c380713847e74eb681270cf077/S00.1/20261214T064834-727352db`: `A.manifest.json`, `identity.json`, `H/identity.json`, `environment.json`, `commands.json`, `parity.json`, `cost.json`, `A-headless.json`, `verdict.md`. |

Игровой код, модели, HEAD и индекс не менялись. В архиве A сохранена первоначальная версия карты; эта запись добавлена только в живой документ после проверки. **Далее [S00.2](DOD_SOA_ECS_EXECPLAN.md#s00-2)**: новый двойной прогон T/R/N/I/P/V. Полная матрица, оконный режим/GPU, WAN, исторический разбор S00.4 и долгий RSS тут не закрывались.


<a id="strict-ecs-s00-2-partial"></a>

### S00.2 · Промежуточная проверка A (14 декабря 2026, Windows) — этап открыт

- **T/R:** два новых запуска готового, проверенного по SHA fd3c test-пакета на A: 210 модульных + 16 интеграционных sim-тестов каждый раз. Два новых вызова A headless CLI: 6 команд и 96 тиков, SHA-256 `b7b1956328abbe774cba8515df32e80177e3be0e612279d8fa29764130c0bdc9`. Безоконный тест того же порядка даёт local/host с VFX и без, 1/4/8 потоков. Это повторное исполнение, не новая Cargo-сборка вариантов и не четыре штатных оконных реплея.
- **N:** два новых прогона V1, штатной роли гостя и 27/27 игровых кейсов на 127.0.0.1. 22 поля структурированных метрик совпали во всех сценах; единственное различающееся поле `host_offered_bytes` (26/27, максимум 2078 Б). Последовательности применения, подтверждение, тайминги контролируемых виртуальных часов, подключение и восстановление совпали. Возможное объяснение — меняющаяся сериализованная длина случайных служебных данных сессии ([session.rs](../src/network/session.rs#L71)); источник разницы до конкретного тика этот журнал не доказывает. Это не измерение скорости сети и не внешняя сеть.
- **I/V:** дважды подтверждены активные модели, совпали SHA схемы сенсоров (`86511b0ce3ab224fd165355089744f63a9a1a18fe1d681dc8c9f224273434576`) и полного экспорта 3 000 кадров (пять seed по 30 s, `5e12da4ae1c644f4f9a56a1e2dfd4eb875f4156cdc8a1ea273ea326c0fabc702`), дважды проверен каталог 667 ассетов, из них 359 входят в поставку. Экспорт исполнялся на A; валидатор каталогов использовал Git-индекс рабочего дерева с перепроверенными байтами A. Один bounded вызов `--audit-balance` завершён по лимиту наблюдения 40 s; режим из [balance_audit.rs](../src/balance_audit.rs#L14) запускает 16 длинных матчей. Нет результата баланса, это не сбой движка.
- **Осталось:** новая двойная Cargo-матрица; штатные оконные профили/QA и четыре реплея R; N — профиль снимков; I — полный корпус, лиги, изолированное обучение и баланс; P — валидные тихие серии 32 сцен и 1/4/8; `to_bits()` двух зафиксированных отличий A/H заново не инструментировали. [Оконный путь](../src/replay.rs#L161) вызывает Macroquad/Windows `SW_SHOW`, поэтому без доступного безопасного режима не запускался. Внешний WAN и выпуск не приняты.
- **Ресурсы:** полезный безоконный пакет занял 4,439,638 Б, низшая свободная отметка 1,404,043,264 Б при резерве 1,342,177,280 Б. Для штатного seeded standard ранее работал стартовый допуск ~2,45 ГиБ всего свободного; полный unseeded debug и release не нужно держать одновременно. Отдельно одобренное удаление ровно 3 538 доказанных старых дублей дало бы 3 779 297 280 Б; на этом шаге ничего не удалялось. Подробности в `disk-handoff.json`.
- **Доказательства:** лаборатория `Anti_VS-DOD-20261213/strict-ecs/a08fedfcde5bd2323acdf2fc351dbbe9c05111c380713847e74eb681270cf077/S00.2/20261214T065322-045c6087`, `commands.json`, `parity.json`, `network-functional-parity.json`, `cost.json`, `disk-handoff.json`. Сохраняются прерванный лог баланса и квитанция S00.1. Следующий шаг пока тот же [S00.2](DOD_SOA_ECS_EXECPLAN.md#s00-2), без перехода к S00.3.

<a id="strict-ecs-s00-2-native"></a>

### S00.2: нативная проверка A, этап не принят

- **Входы:** A неизменен, 1 010 входов, Rust/Cargo a08fedfcde5bd2323acdf2fc351dbbe9c05111c380713847e74eb681270cf077. Индекс 206bbb55…; из входов в корне проекта от A отличается только эта карта. H отдельно: знак нуля отличается на тике 1, скорость Босса на тиках 13–14. Результаты H не переносить на A.
- **T:** первая полная Windows-рука: sim 226 + 2 явных ignored, standard/Iroh 369, LAN-only 136, QA 150, audit 376, workspace all-targets успешен. Вторая свежая рука: sim, default, check, lan, qa; вторая audit не запущена, стартовый допуск 2 420 113 408 Б выше доступного места. Несовместимость qa-panel+Iroh подтверждена отдельной ожидаемой ошибкой сборки.
- **R/V:** оконные семейства с квитанциями: R-audit1, R-package1, R-package2, R-stock1, R-stock2-retry. Headless: 6 команд/96 тиков, b7b1956328abbe774cba8515df32e80177e3be0e612279d8fa29764130c0bdc9; первая native и распакованная standard версии прошли local/host (127.0.0.1) с VFX и без. Повтор окна и отдельные UI/GPU/audio/QA не зачтены без квитанций; при недавнем пользовательском вводе запуск остановлен до открытия окна.
- **N:** V1 и 27/27 штатных localhost пройдены на первой свежей сборке. Во второй нативной сборке V1 и 27/27 обычных localhost сценариев также прошли; 27 сводных рядов различаются только реальным временем wall_s. Stock --audit-perf-snapshots красный в синтетическом сценарии на 8: при генерации стенд подставляет номер места вместо индекса косметики ([bench.rs](../src/bench.rs#L225), [snapshot_validation.rs](../src/network/snapshot_validation.rs#L119), [audit_io.rs](../src/bench/audit_io.rs#L117)). Валидатор, схема и правила не менялись, WAN не запускали.
- **I:** Две нативные руки: побитово одинаковые корпус, schema, фреймы, лиги отбора/holdout, баланс, журнал и расписание без promote. Корпус A — 24 050 строк; архивный H — 25 028. Первое расхождение общих ключей: self_play_solo, seed 88, post-tick 80, Director focus.x (3f000dc6 против 3f000e66).
- **P:** stock --audit-perf-matrix: 32 сцены / 2 048 функциональных samples, затем после 45 контролей crossover получил 4 992 вместо 5 000. Процентное воздействие синтетической способности нарушает [инвариант постоянного населения](../src/bench/audit_matrix.rs#L273). Это не измерение p95/p99. Отдельно LAN-only stock воспроизвёл 4 992/5 000, а точечная правка только crossover дала 48/48 с побитово теми же state/RNG/аллокациями 32 штатных сцен. Это не зачёт stock P.
- **Дальше:** отдельно согласовать идентифицированную версию A-harness-v2 с fixture-only поправками P, N и аудио-профиля V и повторить строгие ворота. Не менять A, красные исходные квитанции, production, декодер и правила. S00.3 не начат. Доказательства: Anti_VS-DOD-20261213/strict-ecs/a08fedfcde5bd2323acdf2fc351dbbe9c05111c380713847e74eb681270cf077/S00.2/full-20261214T070421-acdf61b4, stage-blocked.json. Предложение harness-version-proposal.md: 6e35f2ab2d3e287ffffda26c00d2371ffd6fd602e188a52f4e95a08aeedfa9fd.


<a id="strict-ecs-s00-2-harness-v2"></a>

### S00.2 · Оснастка A-harness-v2 принята для автоматических проверок (14 декабря 2026, Windows) — этап открыт

- **Решение.** `A-harness-v2@e8fff132b3c3e613cfdc3e1619342f7adcc8d14062dde5e2d7e925ad68cdbc03` — отдельная версионированная оснастка двух повторов, не новый эталон и не изменение игры. Immutable A (`a08fedfcde5bd2323acdf2fc351dbbe9c05111c380713847e74eb681270cf077`, 1 010 входов), исторический H, правила, RNG, модели, V1/V7 и Cargo.lock не менялись. SHA overlay `c58db9cb9afce09204b4041e61129ed953619adc453c8caaf752db1be10f5a6d`; SHA манифеста `b46ccf87af5b9946ef67e8bf0edf80497029447d5a2fa4db6980d403249f3177`. Поправлены только синтетические P/N/V в `src/bench/audit_matrix.rs` и `src/bench/audit_io.rs` изолированной копии.
- **Stock A остаётся красным по P/N/V.** P: после обычных 32 сцен и 45 crossover-контролей стенд дал 4 992 вместо 5 000 мобов; v2 исключает процентное оружие только из синтетической сцены постоянного населения. N: у одного сценария 8 гостей синтетический индекс облика был вне каталога; v2 генерирует действующий облик, не трогая декодер. V: stock ожидал 32 одинаковых события после намеренного дедупа до одного; v2 отдельно проверяет принятые предложения и FIFO. Старые результаты/логи не переписаны: `stage-blocked.json` SHA `a46909d23804bfe8c8ad12e2c203b960a1750d7a6a0858175e5be8ff51ce59cd`.

| Набор | Что зачтено на двух независимых Windows-сборках v2 |
|---|---|
| T | Workspace `all-targets`; 371 standard/Iroh, 378 audit/Iroh, 152 LAN+QA, 138 plain LAN, 226 standalone sim + 2 явных ignored на плечо. Ожидаемая единственная ошибка `qa-panel+iroh-net` проверена. У плеч отдельные Cargo-каталоги и закреплённые EXE; standard/audit/QA внутри плеча используют общий граф зависимостей, plain LAN/sim проверены в новых самостоятельных каталогах. |
| R | Headless, standard, диагностические и распакованные local/host с VFX и без, плюс package smoke. На обоих плечах 6 команд и 96 игровых тиков точны: SHA без VFX `b7b1956328abbe774cba8515df32e80177e3be0e612279d8fa29764130c0bdc9`, с VFX `18bd7c267095630672cf923fccb8411a8a34aaa47276d90afd2451ed807a8cb9`. |
| N | 27 обычных localhost-сценариев, 2 V1/perk-проверки и 9 валидных синтетических профилей до 8 гостей на плечо; прежние 5 отпечатков совпали. Только штатные локальные проверки. |
| I | 24 050 наблюдений, 3 000 кадров, 16 сценариев баланса, отбор/holdout, активные модели, seed-202 обучение без promote и расписание повторились побайтно. Сравнение A/H хранит наблюдения скоростей отдельно: знак нуля на тике 1 и скорость Босса на 13–14. |
| P | 10 допустимых плеч A/A + ABBA/BAAB: 32 неизменные сцены × 64, state/RNG/аллокации совпали, фон 3,61–10,41%, разница фона внутри пары ≤4,15 п. п. Не зафиксировано повторяемого p95/p99 ухудшения сверх A/A во всех четырёх парах; это не общая гарантия быстродействия. Для v2 отдельно 48/48 crossover; обучение 1/4/8: 4 плеча, 12 матчей на пул, точные тики/отпечатки. |
| V, автоматическая часть | 667 ассетов, RTX 3050/OpenGL, 108 сценариев и 2 496 измеренных кадров на плечо. Штатная QA: 45 синтетических кликов, 10 клавиш, 18 локальных кадров игрового framebuffer. Аудио: 9 треков, 8 загрузок, FIFO 1/1/8/8 из 1/32/32/32; 128 кадров на сцену, отдельная одиночная UI-заявка принята. Это не проверка слышимости или физического ввода. |

- **Отдельно открыто (ручной V).** Пройти проверенную распакованную сборку: реальный локальный ввод, текст/HUD и пауза, звук и mute, видимость/удар/удаление вне камеры, обычные host Director и guest Boss на LAN/IP loopback. Отметить исход каждого действия по процедуре в handoff; автоматическая QA не заменяет этот шаг.
- **Отдельно открыто (предзамерный GL).** На stock/B1/B2 одинаковы начальные загрузки ассетов, рабочие данные, draw calls, посылки буфера и покадровый отбор; во всех измеренных world/HUD кадрах загрузки текстур равны нулю. Первый различающийся `resident_texture_bytes` уже в первом production-кадре Director/near/single: 112 176 560 / 49 262 000 / 162 508 208 Б соответственно. Это логический счётчик наблюдённых GL-вызовов, не VRAM и не RSS; место разницы ограничено промежутком до первого замера, точная причина не доказана. PNG не заявлены побайтно одинаковыми.
- **Свидетельства.** `локальный архив, S00.2-A-harness-v2-final-handoff.json` SHA `6a0914cf7db6f6c19d9fffb01d429aec92042905a44c0cae1cf2a09ef19a7c3f`; одноимённый `.md` SHA `c1ab8e872b70386adb71f1667663670ff3f922d7b8ab737556f298c9465e8217`; `V-stock-v2-comparative-witness.json` SHA `8f248af0c892c8c7b872b12e22cf84500f896d1588e1d8edd37fa2a0e7726c25`. Фиксация автоматических проверок не закрывает Linux, физическую LAN, WAN или релиз. **S00.2 остаётся открыт; S00.3 не начат.**


<a id="strict-ecs-s00-2-manual-v"></a>

### S00.2 · Подтверждение ручного V (14 декабря 2026, Windows) — частичный V зачтён

- 14.12.2026 10:28:43 UTC пользователь ответил на конкретный чеклист: «всё работает, чекнул». Зачтено ровно перечисленное: verified arm2 package, локальный Босс WASD/Space, HUD/Esc, слышимость музыки/удара и переключение mute `M`; штатные host-Директор и guest-Босс по LAN/IP `127.0.0.1:45678`, движение гостя видно в обоих окнах. Точная цитата, время, идентичность файлов и границы: `локальный архив, manual-v-receipt.md`, SHA-256 `6933ead55ed6d85f5d32c1b29ade839f0e16fc8e4e62c66b491e98adea9f276f`.
- Автоматические T/R/N/I/P/V на `A-harness-v2` зачтены выше по двум независимым рукам; A/H, source/runtime и исходные stock P/N/V red не заменены. В ручном сообщении не запрашивали переподключение, внекадровое исчезновение, физическую LAN, VRAM/RSS или причину GL, поэтому ничего из этого не выводится из ответа.
- **Незакрытый сценарий:** [S00.2](DOD_SOA_ECS_EXECPLAN.md#s00-2) включает набор V, а тот отдельно требует реакцию на попадание и удаление объекта вне камеры. Попадание уже покрыто QA `Director-damage`/HP; автоочистка и пространственный отбор по отдельности не доказывают связку «конкретный видимый объект → уход камеры → штатное удаление → возврат без призрака». Нужен прямой диагностический/интеграционный тест или короткая отдельная проверка. Причина различия GL до первого замера и непроведённые аппаратные VRAM/RSS остаются открытыми ограничениями, а не сбоем логики. **S00.2 остаётся открыт по этому V-сценарию; S00.3 не начат.**


<a id="strict-ecs-s00-2-close"></a>

### S00.2 · Современная база подтверждена (14 декабря 2026, Windows) — этап принят

- **Решение о приёмке:** два независимых автоматических прогона на неизменном A с отдельно версионированной оснасткой `A-harness-v2@e8fff132b3c3e613cfdc3e1619342f7adcc8d14062dde5e2d7e925ad68cdbc03`, ручной V из `manual-v-receipt.md` и отдельное изолированное доказательство внекадрового удаления. A/H, правила, формат V1/V7 и модели не заменены. Stock P/N/V по-прежнему red; старые записи и сырьё сохранены. Ручные действия и слышимость зачтены только в подтверждённом пользователем объёме.
- **Внекадровое удаление проверено отдельно**, двумя release-конфигурациями (`standard/Iroh` и `plain-LAN`, по 1/1 с одинаковым следом). Тот же `ViewBounds::for_submission` и `visible_projectile_slots`, которыми пользуется штатный renderer: тик 0, ближняя камера, host и guest видят `[70001, 70002]`; тик 1, камера в стороне, `70001` ещё жив, отбирается дальний контроль `70003`; тик 2, штатный вход `step_match_with_presentation` истощает TTL `70001`, обычный V1 и интерполяция гостя получают те же оставшиеся ID; при возврате камеры на тике 2 отбирается только сохранённый `70002`. Положительные контроли по обеим камерам, не удаление из фикстуры. Это test-only доказательство производственного отбора отрисовки, не скриншот и не новое утверждение о ручном сценарии.
- **Квитанции:** `локальный архив, accept.json` SHA `93d6d742fb007217d19fe90cb00d621961f14256d01cf160977a80a9fd0ef30a`; `fixture-append.rs` SHA `66438de6d2776dcf79bdc7789f2bdf1cb3015bd2c65a6ae155afeee450f61629`. Ручной receipt SHA `6933ead55ed6d85f5d32c1b29ade839f0e16fc8e4e62c66b491e98adea9f276f`; общий handoff SHA `6a0914cf7db6f6c19d9fffb01d429aec92042905a44c0cae1cf2a09ef19a7c3f`.
- **Ограничения остаются открытыми:** причина различия логического GL resident до первого замера не доказана, аппаратные VRAM/RSS не измерялись; не заявляем побитово одинаковых PNG, отдельного ручного переподключения, физической LAN, Linux, WAN или выпуска. Это не закрытие исторического ECS‑5.2 и не вывод о полной реализации DOD + SoA + ECS. Следующий независимый пункт: [S00.3](DOD_SOA_ECS_EXECPLAN.md#s00-3), независимый диагностический наблюдатель логического состояния.


<a id="strict-ecs-s00-3-observer"></a>

### S00.3 · Независимый наблюдатель (14 декабря 2026, Windows) — этап принят и внесён

- Кандидат `eac3dde223cda69bec35a10aaa63dbdd8614ea3398c4be24765c4e68ca81f6f5`, дельта `ebf773efa26498d0b349b6c88e41fbea8ce1588d7fd92cb686e8b4bc6e974749` от запечатанного A. Независимый `state-observer` без V1-лимита: полный реестр авторитетного `World`, типизированные поля, оба слова PCG (рабочий и сохранённый), старт перед командами, пары команд, барьеры тика и commit. Равные объекты/FIFO не перетасовываются; производные индексы и визуальный поток разделены. Наблюдение выявляет изменения скрытых полей/порядка и 601-го моба при прежнем буфере V1.
- 18/18 целевых release, 387 standard/Iroh, 380 plain-LAN, 387 независимый стандарт из чистого A + exact patch. 369 обычных native release без фичи. На штатном безоконном входе legacy сохранён (6 команд/96 тиков, `b7b19563…`); пять прогонов observer согласованы (685 записей, `8ee0875b…`); реальный enabled presentation tick отдельно подтвердил `Audio → Age → MobDefeated` без влияния на логику. Две предшествующие красные диагностические квитанции (ограничение размера и stale Cargo) не заменены успешными.
- Полный handoff находится в `локальный архив, a08fedfcde5bd2323acdf2fc351dbbe9c05111c380713847e74eb681270cf077, S00.3-HANDOFF.md`; full proof SHA `4f5aafb5d518a91b5370355042e9a34192d498f9c6aaeea5d160b670511a9d99`. Проверенная дельта внесена в рабочее дерево: 12 прежних путей и 8 новых; подлинность всех 20 postimages и неизменность Git index/HEAD и остальных входов подтверждены. Внешняя побайтовая предкопия и проверка применения: `локальный архив, pre.json` SHA `8c7c66c4de3ff56cacad252ea163db2d4f56429a8c8233758a063c649290d819`; postcheck `code-post.json` SHA `f38412b41ef53ccd786f9c912eb59caaf336e709c16acaaee9e08f9825de729a`. Свежий безоконный smoke с cwd в корне проекта и закреплёнными exact native EXE: feature-off и оба diagnostic replay дали тот же штатный журнал, а 685 записей наблюдателя совпали побитово. Квитанция `smoke.json` SHA `fa7150bd59de9f58314cad3ec4d9f6019b95b15ace98a5d4e579f78fb459b8f3`. A/H и stock P/N/V не менялись. GUI/GPU/Linux/physical LAN/WAN и прежний ECS‑5.2 не приняты этой записью. S00.4 — отдельная архивная проверка H-AoS/H-SoA, не начата.


<a id="strict-ecs-s00-4-historical-ecs52"></a>

### S00.4 · Исторический разбор завершён; скоростные ворота ECS‑5.2 остаются открыты

- H-AoS/H-SoA изолированы от современной A. Два фиксированных сценария: равны 165 772 типизированные записи (16 состояний, оба слова PCG и точные биты) и счётчики работ, кроме дополнительных проверок gem-ID в H-SoA; переназначений в этих сценах нет. За пределами нагрузки правило коллизий исторически отличается. Цепная молния объяснила +4,180/+4,044 мс на 23/30/33 поздней 20k/4. Широкий отбор заменили только в изолированном историческом кандидате на HP/ID/позицию; строгий выбор/порядок и применение сохранены. Повтор: +0,124/−0,235 мс для самой цепи, 22 теста Combat, 1 штатно ignored. Оригиналы и современная A не менялись.
- Прямой H-SoA→кандидат, без нового датчика, A/A + ABBA/BAAB, 320/320 штатных отпечатков/RNG: поздняя орда 20k/4 p99 **14,290→10,170; 15,304→10,126; 14,405→11,331; 14,533→10,377 мс**. Ранняя 5k/4 p99 2,119→2,189; 2,126→2,155; 2,349→2,174; 2,353→2,277 мс против разброса A/A 0,175 мс, знак смешан. В прямом сравнении нет нового устойчивого ухудшения.
- **Отдельно против H-AoS:** остаточный p99 поздней 20k/4 +0,722…1,315 мс (A/A 0,203 мс) во всех четырёх допустимых парах, ранние 5k/4 и 20k/4 также выше. Остаток в Combat распределён между смертью, взрывами трупов, мортирами и другими подфазами. Поэтому прежний **ECS‑5.2 не принят** (§114); результат H не переносится на A. По §70/§90 S00.5 зависит только от S00.1–S00.3.
- Handoff: локальный архив, a08fedfcde5bd2323acdf2fc351dbbe9c05111c380713847e74eb681270cf077, S00.4-HANDOFF.md, SHA 64c362dbc4133c03dd630f174a397b09c00acf876b6ac9759ee92a0155a29038; S00.4-ECS5.2-open.json SHA 3b8cb13c929f7b396bc85013b0e82d3e84bcffa9468a754ee85a19f94846cee4. Кандидат H к рабочему коду не применять.


<a id="strict-ecs-s00-5-independent"></a>

### S00.5 · Независимое воспроизведение stock A принято (Windows)

- Из неизменённого ZIP stock A заново распакованы **1 010/1 010** входов в независимый каталог. Совпали полный отпечаток b8b2cebdd6f5b0f047628b43bf071ce675aa2a245148bb4886c2be12b4555153 и Rust/Cargo 172 входа a08fedfcde5bd2323acdf2fc351dbbe9c05111c380713847e74eb681270cf077. Манифест, эталонный реплей и версия A-stock-a08fedfcde5bd-v1 зафиксированы; отказ не переопределяет эталон, A-harness-v2 и H остаются отдельными.
- В двух новых пустых Cargo outputs нативно собраны headless и стандартный Windows/Iroh app. Новый headless 179797908cb2c1a6f4f96eaa0a8c2b64e2c57423a8499f3e1acb5bed3f9ef92b; новый стандартный EXE ed647698d76b50d52baf6482b63948f10f6815728b60518d727e0ca37ec8a829. Связь app и sim с независимым A подтверждена исходными путями Cargo и fresh=false; старый stock standard EXE 1f2de66daa10a736dd5f3b06005cedb4ed2de142bcea639efd4b321f14ec216d был отдельной положительной стороной. Тот же физический EXE, отдельная побайтовая копия и подмена заявленного SHA были отклонены до запуска.
- Штатный безоконный реплей из новой распаковки: отдельные headless и standard/Iroh EXE, включая standard 1/4/8 потоков, совпали с архивом побайтно (6 команд/96 тиков, SHA b7b1956328abbe774cba8515df32e80177e3be0e612279d8fa29764130c0bdc9). Полный stock standard release workspace заново: 369 прошли, 0 ошибок, 10 штатно ignored. GUI, полевую LAN, Linux/WAN и производительность не проверяли повторно; прошлые ручные/сетевые статусы не заменены. ECS‑5.2 исторически остаётся открытым отдельно.
- Квитанции: локальный архив, a08fedfcde5bd2323acdf2fc351dbbe9c05111c380713847e74eb681270cf077, s005-accepted-with-standard.json SHA 09a4da3c0015dc00f887b5c73a994d939e50e5c06e911bfc0cbce64cf7f45aee; стандартный workspace SHA cf06522fed8cf1fbf349a44952d4589615aa15c94abe77c9c3c92fd4c48c6a12; P1 headless SHA bd0cb4f3948cf3def4410eef807f371dc5264960f0b2d0f7c049e7aac54f6621. Следующий этап S01 не начат.


<a id="strict-ecs-s01-1-partial-runtime-ledger"></a>

### S01.1: частичный реестр данных; этап открыт

Точная база: 1 018 файлов рабочего S00.3; HEAD 47753281b1481a07ca05700c15c7f7882c855531; содержимое 6dc8b5bd132c9e0beb2b9d7eb35fdac3d249c301baee48a2925304e4d44ba5aa. Проиндексированы все 177 Cargo-релевантных Rust-путей из 20 cfg-случаев. Проверено 27 рабочих наборов Combat (134 логических пути), 16 наборов Skills/Movement (77 путей), места записи/чтения 23/13/38/19 физических колонок Mob/Structure/Boss/Director. Отдельно описаны локальная проекция, обычные очереди V7, окно/HUD/звук/GL, trainer/QA/CI и упаковка. Колонки составных значений остаются долгом строгого критерия, даже в типизированной Table. AVSS V1 неизменна: Projectile переносит id, Acid не переносит id/owner; гостевые лужи получают собственные локальные id.

Свидетельства (ПК, локальный архив, s011-count-evidence-v2): s011-one-ledger-with-counts.json SHA-256 bbe8380720ce9f08dca095f816de1124e31f87c11726642434821ad45e0a36a2, count-only-evidence.json SHA-256 ffca53e8483db311d13655c7e4643a8c9100afdeafce50d3fc99312893e3e32c. Изолированный docs/architecture/data.toml SHA-256 678f2299b9dc97126406230ee8cb946a02c0765b42b79bb836a8feb1cafd8bf2 в рабочее дерево не перенесён.

Обычный native headless с замороженными активными моделями: seed 0xBADC0FFE, 55 с, 1/4/8 Боссов, 1100 тиков, один поток. По 56 типизированных checkpoint в каждом наборе состояние/RNG, derived и visual совпали с выключенным/включённым подсчётом. Наблюдалось 232/893/937 мобов, 4/21/49 снарядов, 17/49/61 кристаллов, 0/33/101 пакетов damage FIFO максимум. Отдельный контролируемый валидный 120-tick fixture покрыл 4 лужи, 1 linked drain, 15 damage FIFO и 12 ranged requests максимум с точным паритетом off/on. Это объёмы конкретных сценариев, не задержки, RSS или гарантированный максимум. Штатный 96-tick replay дважды дал b7b1956328abbe774cba8515df32e80177e3be0e612279d8fa29764130c0bdc9; неверный корень оснастки отказал до запуска сценария.

Открыты 01.kernel-remaining (остальные действительно используемые вложенные наборы ядра), 02.menu-and-gallery (рабочие наборы меню/галерей/атласов и границы), 03.tools-and-tests-residual (активные генераторы/прочие инструменты и семантика тестов, историческое отдельно), 04.saturated-case (более плотный/длинный современный профиль объёмов; нагрузка, capacity и типичный размер раздельно). GUI/физическую LAN/WAN этой серией не проверяли. S01.2 не начат.

Только эта секция добавлена 2026-12-14T12:57:31.998588+00:00; предыдущие байты карты сохранены.


<a id="strict-ecs-s01-1-v7-address-join"></a>

### S01.1: V7, проверка привязок; §121 открыт

На том же снимке S00.3 и том же знаменателе V6 (4 681 адрес) доказано 288 дополнительных привязок к именованным данным: 1 245 → 1 533 привязанных, 3 436 → 3 148 ещё не сопоставленных. Это адреса проверки, не дефекты, не отдельные сущности и не процент архитектуры. Закрыты прежние примеры MatchResult (итоги матча и раздельные роли обучения) и windows::State.bindings (собственная TLS-таблица регистратора, не память драйвера). Отдельно сверены Grid/Inventory, QA-буферы и два действующих CI-инструмента. Три перехода одного значения к полю результата, семь повторных обращений к уже названным Python-коллекциям, восемь отрицательных контролей регистратора. Реальные размеры не выводились из capacity, GUI/сеть/новые замеры не запускались.

Квитанция s011-qualified-reconciliation-v7/v7-against-v6-sealed.json SHA-256 b336607d6a79f5e3e4686ab057e1a1b817f9327d65ebc19f0d0fdb0c7ec91bd4; остаток v7-open-rows-same-v6-denominator.json SHA-256 61c145a20bac006719675d3fca47a01fb6f869a4f148fbf9fef10e3dfa0fec96. Следующие узкие кластеры: CUES, QA Op, обычные стабильные weapon/passive ID V1, редкие TLS/макро и C#. Полный критерий §121 не принят; data.toml не перенесён, S01.2 не начат. Запись карты 2026-12-14T13:38:10.032134+00:00 UTC.


<a id="strict-ecs-s01-1-v10-address-join"></a>

### S01.1: V10, частичная сверка; §121 открыт

Список той же ревизии и с тем же знаменателем 4 681: после V7 (1 533 привязки) сверено ещё 1 146 адресов. На V10 сопоставлено 2 679, остаётся 2 002 без точной привязки. Это не процент готовности, не число дефектов и не число самостоятельных хранилищ. Последний срез V10 даёт 450 адресов / 447 канонических листьев: fitness panel (91), live matrix (88), neural net (48), Passives (121), Evolutions (102). Разведены рабочие данные, диагностические фикстуры, экспорт и офлайн-оснастка. Новых сборок, замеров или игровых проверок не было.

Квитанция s011-qualified-reconciliation-v10/v10-against-v9-sealed.json, SHA-256 879771d98cd6a7bea194af2509faa3465f310320e57e66d8e71d1b999ff36602; остаток v10-open-rows-same-v6-denominator.json, SHA-256 157b8b603cb12dc2f71f3306df0d5bb7930e0af12edb360e95508a9360dc1b57. §121 не принят; data.toml в рабочий проект не переносился, S01.2 не начинали.


<a id="strict-ecs-s01-1-v18-v22-partial"></a>

### S01.1: V18–V22, частичная приёмка (§121 открыт)

Поимённый адресный знаменатель V17: 4 681/4 681, незакрытых адресов 0. Это не оценка архитектуры в процентах. Для 55 из 67 именованных семейств есть размер в явно указанном режиме; 27 рабочих наборов Combat учитываются отдельно. Осталось 12 оговорок о типичных размерах активного переменного состояния: 3 offline/QA, 1 nested MatchResult, 3 визуальных/аудио и 5 прикладных session/opaque. Размеры, типы, владельцы и минимальное недостающее доказательство указаны поимённо.

V18: одно принятое Windows/Iroh окно в фиксированной Local/VFX сцене, 290 кадров, очередь перед сортировкой 1 Actor + 0 Set + 1 Player = 2; 96 тиков/6 команд и журнал SHA 18bd7c26… совпали с безоконным эталоном. V19–V21 разнесли подтверждённые размеры рабочих наборов, фиксированные формулы и ранее записанные named-профили. V20: один release test, шесть валидных авторских проверок и typed ring без сокетов; 13 P2-снимков и 46 логических эффектов совпали при выключенных/включённых счётчиках. Это не распределение обычных игровых сцен. V22: на сохранённых fixture-строках отдельно досчитано 28/44 групп анализатора, обычные/смешанные 16 остаются явно не аттестованы.

Квитанции (изолированный каталог s011-prepublication-v22): s011-v22-static-receipt.json SHA-256 035ab7fffaf25f293288e5555d90a86cff97c6d387a18b2ed6c7dcb2a07188f1; s011-v22-finite-12-scope-ledger.json SHA-256 399983be30421c593d0ca426ec591a8776fb031f40298defcff645603f411b69; independent-v22-static-check.json SHA-256 4fa04e32c4fb9ca6ad181d62919af6ca604950a84d2a0c0ec7bf98e7897ad33b. Непроверенные режимы не объявлены исключениями. Разрешённый тест не измерял VRAM/RSS, производительность или физическую сеть. §121 не принят; draft data.toml в рабочий проект не переносился, S01.2 не начиналась.


<a id="strict-ecs-s01-1-accepted"></a>

### S01.1: реестр наборов принят (§121)

Рабочие документы: [реестр наборов](architecture/data.toml) и [границы свидетельств](architecture/data-evidence.md). На зафиксированном исходном срезе проверены **94 набора** (67 именованных семейств и 27 рабочих наборов Combat) и **4 681 адрес исходника** без открытых адресов в зафиксированном перечне. Указаны физические типы и владельцы данных, ключи, область жизни, читатели/писатели, фаза и порядок, источниковые границы и размеры в явно названных режимах. Эта приёмка реестра не объявляет весь проект перенесённым на DOD + SoA + ECS.

Последние узкие проверки: анализатор — все 44 группы сохранённого корпуса; текущий headless-оценщик — две активные соло-пары (по 5 оружий и 4 пассивных умения); логический QA-журнал — длины 1/5/5/9/10/12 с сохранением порядка при сбросе сцены; три буфера приложения — одна существующая корректная V1-фикстура в памяти, отдельно от внешней памяти. Одна штатная LAN-проверка гостевой очереди дала два наблюдения размера 1 в фазе владения, два размера 0 после удержания и одно размера 0 после типизированного применения. Ноль на внешней границе, отдельный latest и исходниковый предел 3 не смешиваются с наблюдением внутри владельца.

Именованные активированные сценарии не описывают все режимы и частоту обычной нагрузки. Не восстановлены результаты 22 поисков старого ablation-отчёта и прежняя длина GUI QA-журнала; новые узкие наблюдения не заменяют эти сведения. Не подтверждены общий максимум очередей, непройденные режимы, Iroh/WAN, физическая LAN, реальный вывод аудио, Linux, VRAM/RSS, FPS или p95/p99. Исторические открытия и ограничения предыдущих этапов не пересматриваются.

S01.2 не начат. Следующий отдельный пункт плана: [реестр систем](DOD_SOA_ECS_EXECPLAN.md#s01-2) с полями, владельцами, порядком, ресурсами и границами применения.


<a id="strict-ecs-s01-2-accepted"></a>

### S01.2: реестр систем принят (§122)

Рабочие документы: [реестр систем](architecture/systems.toml) и [границы и доказательства](architecture/systems-evidence.md). Точная версия r3: исходные 1 020 входов `690824e4…`, реестр `aed59dde…`, патч из двух новых документов `372fcbeb…`. Независимая статическая сверка: **365 записей**, **1 574 ссылки на исходники**, двусторонняя привязка **94 из 94 наборов**, **45 названных путей утилит**, в том числе **12 границ внешних процессов**. Учтены авторитетные фазы симуляции, обычные кадр и сессия, порядок обучения/анализа и поддерживаемые утилиты. Изолированная гостевая проекция не является вторым авторитетным World; реализация транспорта и его внешняя приёмка сюда не входят.

Повторная статическая проверка итоговых масок r3: **108 вариантов графа**, **213 804 проверенных упорядоченных конфликтов**, **7 отрицательных контролей** и **6 дополнительных проверок входных условий**. Это не прогоны игры, не результаты производительности и не доказательство по произвольным будущим вызовам. Для магнита слот 0 использует ранний снимок, остальные слоты читаются текущими; чёрные дыры используют свой временный буфер и прямые изменения Боссов, не общий FIFO урона; попадания двух фракций имеют разные точки применения. Старая цифра из P1 относится к прежней версии масок. Игровые исходники, A/H, модели и Git index не менялись; прежние результаты и непроверенные внешние условия сохраняются.

Следующий отдельный пункт: [S01.3, архитектурная проверка](DOD_SOA_ECS_EXECPLAN.md#s01-3). Постоянный инструмент, CI и отрицательные примеры S01.4 этим статическим реестром не заменяются.

### S01.3 — два зарегистрированных чтения Combat (частично)

В [data.toml](architecture/data.toml) добавлена типизированная колонка BossTable.boss_resistances: Column<Resistances> ([bosses.rs:46](../src/ecs/bosses.rs#L46)). В [systems.toml](architecture/systems.toml) уточнены P7.combat.kamikaze ([combat.rs:648](../src/ecs/systems/combat.rs#L648), slot из [259](../src/ecs/systems/combat.rs#L259)) и P7.combat.fifo ([combat.rs:691](../src/ecs/systems/combat.rs#L691), slot из [685](../src/ecs/systems/combat.rs#L685)). Общий доступ на чтение — [combat.rs:292](../src/ecs/systems/combat.rs#L292); прежний агрегат bh, порядок и маски записи не менялись.

Изолированный strict CLI подтвердил 2/2 точных связи (на прежнем реестре 0/2), проверены неверные owner/slot/type и пропущенная роль чтения; schema — 129 колонок, data/systems — 94 взаимные связи, предыдущий entry-world PASS. Это поправка только документации, без изменения игрового кода, порядка или CI; общая сверка доступов к World, структурных записей и §123 остаются открытыми.

### S01.3 — три связи структурных записей ProjectileTable (частично)

В [data.toml](architecture/data.toml) и [systems.toml](architecture/systems.toml) закреплены существующие hero push ([skills.rs:2260](../src/ecs/systems/skills.rs#L2260)), stable retain ([combat.rs:1198](../src/ecs/systems/combat.rs#L1198)) и phantom push ([combat.rs:1314](../src/ecs/systems/combat.rs#L1314)). Для phantom указаны ресурс kernel.projectiles в P1/P7 и запись pr@after_combat. Игровой код и порядок не изменялись.

Строгий CLI подтвердил 5/5 семантических связей; точных физических якорей в каталоге 4/5, это отдельный счётчик. На этих байтах реестра свежая статическая модель P1 проверила 108 сценариев: 213 804 → 213 858 упорядоченных пар. Все 54 новые пары — expiry → mob_deaths на живых ветках; терминальные ветки прежние. Старые Combat/entry-world проверки с закреплёнными хешами не повторялись на этой ревизии. Остальной World, другие структурные писатели, CI и §123 остаются открытыми.

### S01.3 — точные связи AcidPoolTable (частично)

В [data.toml](architecture/data.toml) и [systems.toml](architecture/systems.toml) закреплены [Skills append:1646](../src/ecs/systems/skills.rs#L1646) и [Movement retain:405](../src/ecs/systems/movement.rs#L405). AcidPoolTable.next_id: usize — отдельный ресурс таблицы, не девятая колонка и не третья запись состава: [prepare:21–22](../src/ecs/acid_pools.rs#L21) присваивает id и проверяемо увеличивает счётчик перед packed push.

Строгий CLI подтвердил 2/2 семантических связей и 2/2 физических якорей, а также отдельную роль next_id. Свежая статическая модель P1 на этих байтах: 108 сценариев, 213 858 конфликтующих пар до и после; 10 224 новых пересечения pools уже покрыты существующим порядком. ProjectileTable strict 5/5 и schema 129 колонок/94 взаимные связи. Игровой код и порядок не менялись; старые Combat/entry-world проверки с закреплёнными исходниками на этой ревизии не запускались. CI и весь §123 остаются открытыми.

### S01.3 — точная запись добавления BlackHoleTable (частично)

В [systems.toml](architecture/systems.toml) закреплён существующий push [skills.rs:2243](../src/ecs/systems/skills.rs#L2243): P1.skills.heroes получил pools@now общего семейства луж и чёрных дыр, P7.skills.hero_clone — точную роль authority.holes и взаимную связь с семейством. data.toml, оба физических якоря, выдача ID и порядок holes → heroes не менялись.

Строгий CLI подтвердил 2/2 семантических связей и 2/2 физических якорей. Свежая статическая модель P1 на этих байтах: 108 сценариев, 213 858 конфликтующих пар до и после; 2 340 дополнительных пересечений pools уже покрыты существующим порядком. AcidPoolTable 2/2, ProjectileTable 5/5, schema 129 колонок и 94 взаимные связи. Игру и старые закреплённые Combat/entry-world проверки на этой ревизии не запускали. CI и §123 остаются открытыми.

### S01.3: связи StructureTable (частично)

Уточнены физические операции и владельцы StructureTable в data/systems: выбранные команды стены и алтаря, neural и fallback Director, fresh World setup сцены и evaluator, клетка героя. Setup не приписан гостю или фазе тика. Combat P1/P7 без изменений, добавлен лишь физический якорь стабильного retain. Derived очереди/credits и декларативный guest owner не засчитаны как изменения состава.

Изолированный strict CLI: 5/5 физических якорей и 10/10 связей; прежний снимок остаётся 1/5 и 1/10. P1: 108 сценариев, 213 858 → 213 966 упорядоченных конфликтных пар. 108 добавленных dec.upkeep → skills.heroes по st уже следуют исходному порядку; 2664 дополнительные пересечения st относятся к ранее упорядоченным парам. 69 тестов утилиты; exact schema 129/94, BlackHole 2/2, Acid 2/2 и отдельный singleton, Projectile 5/5. Игра и CI не менялись; §123 открыт.

### S01.3: связи GemTable (проект записи после приёмки)

Статически подтверждены 5 физических записей по 6 маршрутам: Combat append после отдельного World ID ledger, один стабильный retain для проходов 70/140, pickup retain, нынешний magnet clear и Skills hero absorb. Подготовка drop/ключей/эффектов, позиционное притяжение, QA/test-вставка и декларативный guest отделены. K3 и исторические правила не менялись.

Изолированный строгий CLI: 5/5 физических якорей и 6/6 связей на предлагаемой паре; live остаётся 0/5 и 0/6. Новая P1 запись g@now читается/пишется только для Skills hero absorb: 108 сценариев, 213 966 → 214 074 упорядоченных конфликтных пар, 108 новых Skills heroes → Movement gem pull уже следуют исходной последовательности, 1938 дополнительных пересечений в прежних парах. 72 теста утилиты, схема 129/94, Structure 10/10 + 5/5, BlackHole 2/2, Acid 2/2 + singleton, Projectile 5/5. §123 не закрыт.

### S01.3: связи BossTable/BossRoster (проект записи после приёмки)

BossRoster — реэкспорт BossTable, не второй владелец. В текущем authority World первый слот всегда PlayerId 1; generic from_players сохраняет порядок входа и не обещает primary в первом слоте. Guarded join добавляет в конец, только успешный новый join масштабирует HP выбранных обелисков. Обновление существующего ID и Disconnect не удаляют строку. Restart создаёт целый новый World, не переставляет существующий roster. 38 колонок (32 copy + 6 borrow); BossInventory — вложенная колонка, count — наблюдаемая len.

Изолированный strict CLI: 2/2 физических якорей, 5/5 связей состава и 2/2 role-only на предлагаемой паре. В старой паре уже 2/2 role-only, но 0/2 физических и 0/5 membership. Свежие P1: 108 сценариев, 214 074 → 214 074; маски, перечень полей и последовательности не изменились. 77 тестов утилиты, схема 129/94 и прежние scoped gates. §123 не закрыт.

### S01.3: структурное владение DirectorTable

[World::with_rng](../src/ecs/world.rs#L706) собирает ровно одну строку Director ID 1, независимо от роли. 19 copy-колонок; count вычисляется. Перезапуск заменяет весь World; профиль роли меняет данные Босса, а команды и тики Директора меняют выбранный ряд и значения вложенных фиксированных массивов. Тестовые append/clear и гостевая проекция не входят в authority census.

Только systems.toml: три точные связи fresh Authority, whole-World restart и seeded evaluator с kernel.director. Stock strict: 1/1 physical, 0/3 membership; с реестром: 1/1 и 3/3, прежние scoped проверки сохранены. P1: 108 сценариев, 214 074 конфликтных пар до и после; маски, последовательности и владельцы P1 не изменились. §123 остаётся открытым: structural gate MobTable и отдельная гостевая граница VisibleMobs; World access / CI — отдельные ворота.

### S01.3: структурное владение MobTable

World владеет 23 согласованными колонками MobTable (12 + 11). Резерв 3000 не создаёт мобов; restart заменяет весь World. Три точки append (squad, targeted, clone) отдельно от стабильного Combat retain. До compaction дренируется очередь попаданий; обход смертей в исходном порядке, порядок выживших сохранён. Grid repair, очереди spawn/drop/clone, индексы, координаты и выборочные HP/кредит не меняют состав. World ID, учёт спавна в первом Director и отдельная гостевая VisibleMobs не смешаны.

Stock strict: 2/4 membership, 0/1 пустое создание, 0/12 маршрутов. С проверенной парой реестров: 4/4, 1/1, 12/12. P1: 108 сценариев, 214074 → 214074 упорядоченных конфликтных пар; новых или исчезнувших пар нет, порядок не менялся. Явные пересечения доуточнили ID, derived grid и отдельный Director spawn count. §123 открыт: VisibleMobs, более широкая проверка доступов к World и CI отдельно.

### S01.3: VisibleMobs — объявленная гостевая граница

Подтверждены 12/12 типизированных колонок (src/ecs/mobs.rs:40–55), отдельно от авторитетной World.mobs: MobTable (те же 12 внутри составного хранилища плюс 11 симуляционных; не второй World). 10/10 объявленных связей по текущим data.toml/systems.toml: владелец ClientProjection, отдельные записи гостевой таблицы и позиции, отдельные tracks и derived grid; 0 зарегистрированных обратных связей в 75 строках P1. MatchView.mobs — общий &VisibleMobs, RenderFrame несёт этот view; штатный renderer отбирает по позиции и радиусу до чтения выбранной строки. Непрозрачные адреса использованы только как уже утверждённые locators, не как доказанные места исполнения.

Static Windows/Linux standard и LAN-only: 8/8 именованных app+sim вариантов; schema 129/94, 8 предыдущих scoped gates повторены, 10 отрицательных контролей сработали. P1-маски не изменены. Объявленная граница PASS; строгая проверка физического состава, порядка и исчерпывающего отсутствия обратной связи внутри непрозрачной реализации не выполнена и остаётся OPEN. Не общий census World и не CI; §123 не закрыт.

Строгий CLI: exit 1 (OPEN). Места физической записи, порядок и ID, а также отсутствие обратной связи при исполнении внутри непрозрачной реализации не подтверждены.

### S01.3: World / Combat projectile contacts — узкая проверка direct access

Срез combat.rs:427 → resolve_projectile_contacts :806 и selector :757. Selector получает только shared SoA-колонки, общий spatial grid и отдельный scratch; selected writes работают после отбора. Boss-снаряд разрешает контакты по порядку, читая текущее HP после предыдущего снаряда; Director отдельно накапливает ranged boss_hits и director_poison_slots, применяя урон до яда. Чтение Boss resistances в :1046 прямое, не через прежний accessor. В реестре разделены scratch/read, записи выбранных значений (в т. ч. RMW knockback/poison/tally), производное и представление. Выбор grade_pestilence в :420 — read-only выбор первого Director на стороне caller/init, передаётся как u32 по значению; точная регистрация этого init-входа остаётся отдельной, это не доступ resolver к World.directors.

Независимая изолированная реконструкция: stock strict 0/12 (exit 1), точная новая пара 12/12 (exit 0), schema 129/94, 365 систем (1729 source refs). Восемь предыдущих scoped gates и schema без поведенческих изменений; непринятые/смешанные пары остаются красными. P1 на той же паре: 108 детерминированных сценариев, 214074 → 214074 упорядоченных конфликтных пар, 4302 дополнительных пересечения в уже упорядоченных парах, 0 новых/исчезнувших/неупорядоченных. Общий World, непрозрачные области, CI и §123 не закрыты; игру не запускали.

### S01.3: World / Combat init и передача значения

combat.rs:419–420 → :422/:427. :419 читает живые строки BossTable в порядке плотных слотов (id, HP, позиция, invulnerability timer, shared inventory), строит производный CombatScratch.profiles и не пишет в BossRoster. :420 читает первый Director через shared first(): slot 0 при наличии, pure zero иначе; используется copy-колонка grade_pestilence: u32. Один локальный u32 передаётся по значению обоим потребителям. Это read dp@now в P1.combat.init, не прямой доступ resolver к World.directors. Read bt@after_move относится к профилю, writes cs@combat и существующий отдельный grid repair сохранены. P7 и текущая запись P1.combat.projectiles не изменены.

На точной изолированной паре: stock strict 0/4 (exit 1), proposed 4/4 (exit 0), schema 129/94, 365 systems, 1742 source refs. Прежние восемь scoped gates, schema и contact 12/12 сохранены. Неподдержанные пары, изменённые типы и legacy-вызов без допущения не проходят. P1: 108 сценариев, 214074 → 214074 упорядоченных конфликтных пар, 774 новых пересечения в уже упорядоченных парах (bt 693, dp 81), без новых/исчезнувших/неупорядоченных пар. Это только граница init/delegate, не весь World, CI или §123.

### S01.3: World / Combat — авторитетная очередь урона, scoped

combat.rs:426 → :675–747, один проверенный producer VampiricAura/SoulFeast (skills.rs:1313–1330). Два авторитетных промежуточных буфера: FIFO пакетов и связанный FIFO диапазонов [start,end); второй лежит в TickScratch, но участвует в авторитетном уроне/лечении. Пакеты применяются в исходной очередности и до projectile contacts/compaction. Mob: dense index проверяется по stable ID с fallback; HP/credit только при фактическом снятии HP и наличии владельца. Boss: lookup владельца или первичный слот, обход no-op и запись фактически снятых HP; Structure: точный ID и gate, положительный debit для credit, отдельный staging представления. Лечение на последнем ordinal диапазона, capped по накопленному applied HP и при живом найденном Boss. Закрытие диапазона не сдвигается при пропущенной цели; буфер возвращается только при исходном условии пустой новой очереди.

Точный scoped strict: stock 0/8 (exit 1), предложенная пара 8/8 (exit 0); schema 129/94/365/1818, девять прежних gates + init 4/4 + contact 12/12. В P7 отдельно подтверждены still-time и BossTable.boss_damage_taken_timer:f32; точный общий P1 typed lane таймера у всех shared helper callers остаётся OPEN. P1: 108 сценариев, 214074→214416; +342 уже упорядоченные пары (234/54/54), +5175 дополнительных полей в прежних парах, без удалённых/неупорядоченных и без перестановки. Игра и четыре исходных FIFO-теста в этом срезе не запускались. Это не полный P1/FIFO, не другой producer, не :427–429, не World целиком и не §123/CI.

### S01.3: World / BossTable — общая P1 lane таймера получения урона

Отдельный bdt — BossTable.boss_damage_taken_timer:f32, не bt и не still-time. Стартовое значение 0 на новой строке; обновления относятся к выбранному Boss. Девять игровых делегатов сброса: Black Hole, два места для основного Boss и два для дополнительных в Movement, четыре последовательных маршрута Combat (Mob → Kamikaze → FIFO → Projectile). Сброс требует фактически снятых положительных HP; поглощение, иммунитет и остальные no-op не пишут таймер. Meditation уменьшает положительное значение с clamp до проверки допуска. До этих записей обычные Director/Boss AI читают текущее поле. Diagnostic observer и replay — терминальные чтения, не новый писатель; guest только по прежней декларации.

Изолированный strict 0/12 (exit 1) → 12/12 (exit 0); предыдущие девять ворот, FIFO 8/8, init 4/4, contacts 12/12 прошли на обеих точных парах. Схема 129 физических колонок / 94 набора / 366 систем / 1943 source refs. P1: 108 сценариев, 214416 → 214416 пар, без добавленных, исчезнувших или неупорядоченных пар; дополнительные 26676 пересечений этой lane уже покрыты существующим порядком (включая консервативный World wildcard). Контроль со снятием барьера выявляет 2418 неупорядоченных timer-пересечений. Закрывается только ранее открытый точный timer lane в проверенных маршрутах. Старый FIFO receipt остаётся свидетельством своего среза. Игра и gameplay-тесты не запускались, остальные producers, :428–429, World целиком и §123/CI не закрыты.

### S01.3: World / Combat — отложенные эффекты Chain и Mortar

combat.rs:427 → :428 → :429, затем :431 и :433. Точные промежуточные очереди CombatScratch: chq Vec<ChainLightning> и mtq Vec<(Vec2, f32, f32, Option<PlayerId>)>. Они несут данные для игрового урона до обработки по порядку добавления; nearby, visited и derived grid — отдельные временные данные. Пять producer sites 889/903/915/931/943 сохраняют ID владельца и исходный порядок. Условные RNG rolls и повтор FateWeaver остаются у producer, не в потребителях.

Chain выбирает ближайшую живую цель по pos/HP/ID, строго внутри радиуса, при равенстве остаётся первая в порядке запроса; исходный ID уже помечен. Обновляется выбранный slot без промежуточной компактации. Положительно снятые HP с owner дают авторство; knockback условно прибавляется независимо от HP, если нет иммунитета. Включённое представление добавляет упорядоченную visual bridge World.lightning_arcs, не новый источник урона. Mortar видит живую HP после Chain и предыдущих взрывов, отбирает по строгому радиусу и пишет только выбранные HP/credit, без knockback, дуг или игрового RNG. Звук/частицы — отдельный вывод.

Точная изолированная проверка 0/12 (exit 1) → 12/12 (exit 0); унаследованные девять проверок, timer 12/12, FIFO 8/8, init 4/4 и contacts 12/12 на обеих точных парах. Schema 129/94/366/2140. P1: 108 сценариев, 214416→214362 учтённых пар; +54 уже упорядоченных Move.arc→Chain и −108 ошибочно приписанных Chain пар с RNG lease/commit; 0 неупорядоченных. Контроль разрыва порядка обнаружил 1044 пересечения по каждой промежуточной очереди. Это сверка масок, не изменение расписания или замер скорости. Игра, два имеющихся gameplay-теста и исторический H-профиль не запускались. Остальные World-пути, :431/:433, §123 и CI не закрыты.

### S01.3: World / ProjectileTable — точная граница lifetime и stable retain

combat.rs:427–429 → :431 → :433. Movement ограничивает последний sweep через dt.min(lifetime); контакт использует старую живую часть срока и списывает pierce до expiry. В :1192–1196 все текущие f32 lifetime уменьшаются один раз на переданный dt; при остатке <= 1e-4 записывается +0.0, затем прежний :1198 оставляет только lifetime > 0 и pierce:u8 > 0. Обычный живой шаг передаёт FIXED_SIM_DT по значению, не читает World.clock или MatchRules в helper. Terminal/no-living ветка в expiry не входит.

Одна прежняя membership-операция :1198, не второй structural writer. Один стабильный проход перемещает 14 согласованных колонок и обрезает хвост; slot может измениться, ID и остальные значения живой строки остаются связанными. Mob grid и временные contact индексы обрабатываются отдельно. Здесь нет allocate ID, правил XP/дропа, записи RNG, новой cache или presentation. Прежний Projectile gate 5 semantic / 4 physical сохранён.

Изолированный strict 0/8 (exit 1) → 8/8 (exit 0); прежние девять проверок, staged 12/12, timer 12/12, FIFO 8/8, init 4/4 и contacts 12/12 на обеих парах. Schema 129/94/366/2189. P1: 108 сценариев, 214362→214362 пар, без добавленных, исчезнувших или неупорядоченных; убрано 81 ложное пересечение rules в уже существовавших парах. Контроль разрыва порядка обнаружил 4239 pr-пересечений. Это точность реестра, не изменение игрового порядка. Игра, два исходных gameplay-теста и замеры не запускались. :433/World целиком, §123 и CI не закрыты.

### S01.3: World / MobTable — снятие погибших строк и локальный пересчёт сетки

`combat.rs:426→427–429→431→433→434`. На живой штатной ветке FIFO уже обработан; `:1203` только в debug читает пустоту `World.damage_queue: Vec<DamagePacket>` перед уплотнением. Это не повторный drain и не проверка в release. В P1 этот диагностический read консервативно записан как `fifo@after_combat`; отдельные heal receipts не приравнены к очереди. Ветка без живого Босса сюда не входит.

Физическое снятие строк одно, уже учтённое `:1214 → mobs.rs:379/390/400`. Колонка `Health.current > 0.0` оставляет живых; только погибший старый слот передаётся колбэку с заимствованной строкой до переиспользования слота. Прямой проход по исходным слотам, общие swap и хвостовое усечение сохраняют порядок и соответствие всех 12 + 11 колонок. `usize` ID и значения у выживших не меняются, но плотный слот может измениться. Это не запись значения позиции и не новый structural writer.

Только при изменении длины `:1300–1306` локально перестраивает производный `SpatialGrid` из среза позиций после уплотнения. Если выживших нет, сетка очищается; если длина не изменилась, локального rebuild нет. Сетка хранит плотные слоты, а не стабильные Mob ID. Проверка и возврат scratch в `:440–448` относятся к другому проходу.

Узкий статический strict: 0/8 (exit 1) → 8/8 (exit 0); прежние 15 scoped gates, включая Expiry 8/8, проходят на точных парах; схема 129 / 94 / 366 / 2249 source refs. P1: 108 сценариев, 214362 → 214362 упорядоченных пар, +423 пересечения FIFO в уже упорядоченных парах, 0 новых, снятых и неупорядоченных пар. Контроль разрыва порядка выявил 1098 FIFO-пересечений. Модель расписания не меняет игру. Два существующих gameplay-теста сверены по исходнику, но не запускались. Награды/XP/атрибуция, RNG/phantom/corpse, поздний repair, guest/opaque, World целиком, §123 и CI остаются вне этого доказательства; быстродействие не измерялось.

### S01.3: World / StructureTable — отбор разрушенных строк и reset обелиска

`combat.rs:433 → :434 → :436`. На ветке живого Босса в `:1336` до прохода один раз вычисляется `OBELISK_BASE_HP_PER_BOSS × max(1, living_boss_count) as f32`: helper читает текущее здоровье из `World.bosses` (`BossRoster` является `BossTable`, не отдельным хранилищем). Это не число всех слотов и не состояние до урона. P1 регистрирует дополнительное чтение `bh@after_combat`.

`:1337` остаётся прежним физическим writer. `retain_live_or` читает только Health у живых; mutable alias table + slot используется лишь для уже неживых. Активный неживой обелиск сохраняет строку и ID, деактивируется, восстанавливает `Health.max/current` и сбрасывает только `state_timer` в +0.0; записывает одно событие. Неактивный неживой обелиск остаётся как есть, без события. Иные неживые строки записывают событие и удаляются. Все 13 колонок уплотняются вместе в прежнем порядке, без переназначения ID или изменения значений позиций выживших; плотный слот может измениться. Ни нового structural writer, ни дебета `lifetime` здесь нет; Skills timeout/активация — отдельные пути.

Временный `CombatScratch.destroyed_events: Vec<(usize, Vec2, u8)>` фиксирует ID/позицию/тип в порядке выбранных старых строк до уплотнения и передаёт их `:1356` после окончания заимствования таблицы. Это отдельный payload, не владелец состояния строений и не просто рендер. Сам consumer, предложения реликвий, награды/XP/credits, corpse, дальнейший grid repair, guest/opaque и CI не проверялись этим срезом.

Точный статический strict 0/8 (exit 1) → 8/8 (exit 0); 16 прежних scoped gates, включая Mob retirement 8/8, сохраняются на обеих точных парах. Схема 129 / 94 / 366 / 2322 source refs. Свежая P1 модель: 108 сценариев, 214362 → 214362 упорядоченных пар, +1323 пересечения `bh` в уже упорядоченных парах, 0 новых, снятых и неупорядоченных пар; контроль разрыва обнаруживает 10494 пересечения `bh`. Расписание и игровой код не менялись. Один существующий gameplay-тест сверён по исходнику, но не запускался. Это не общая приёмка World или §123.

### S01.3: World / Combat — финальная проверка длины сетки и возврат scratch

`:440–444` после последних Combat children читает текущие `SpatialGrid.entities.len()` и длину ID-колонки `MobTable`. Индекс может быть последним Movement/входным Combat или уже перестроенным в `:1305`; P1 указывает значение к моменту чтения (`grid@after_combat`), а не обещает новый rebuild. Только неравенство запускает перестройку производной сетки из заимствованного текущего среза Mob-позиций. Результат использует плотные слоты, не стабильные entity ID, и не записывает ни состав, ни позиции мобов. Равная длина не доказывает соответствие ячеек. В `:1305` условие другое, изменение Mob-длины до/после compaction; `:415` — самостоятельный входной guard. Повторный rebuild возможен условно, если часть позиций не попадает в индекс даже после перестройки; частота и достижимость этого условия в обычной партии не измерялись.

`:445–448` очищает именно `profiles: Vec<BossCombatProfile>`, `nearby: Vec<usize>` и `projectile_contacts: Vec<ProjectileContact>`, затем перемещает обратно тот же `CombatScratch`, который взят в `:418`. `nearby` уже мог служить временным буфером сырых Gem ID, а не Mob slots; ни те, ни другие здесь не становятся авторитетным состоянием. Что было очищено, сохраняет ёмкость Vec; это не обещание нулевых аллокаций всего прохода и не очистка всех очередей. Оба исхода проверки длины доходят до возврата. Штатная ветка без живого Босса сюда не входит, отдельная очистка FIFO/heal receipts не является этим возвратом.

Точный статический strict 0/8 (exit 1) → 8/8 (exit 0); 17 прежних scoped gates, включая Structure retirement 8/8. Схема 129 / 94 / 366 / 2390 source refs. P1: 108 сценариев, 214362 → 214362 упорядоченных пар, +243 пересечения `mi` в уже упорядоченных парах, 0 новых, снятых или неупорядоченных пар; контроль разрыва обнаруживает 648 пересечений. Новых structural writers нет. Игру и тайминги не запускали. Поведение :436–438, остальные World-пути, opaque и CI остаются вне этого доказательства; §123 не закрыт.

### S01.3: общий реестр локаторов §123 (read-only, частично)

На текущем снимке проверена проекция Cargo/cfg: 18 статических профилей, 380 контекстов и 177 файлов. Из исторической матрицы исключены 2 probe-only и 2 неподдерживаемых QA+Iroh случая; 9 файлов опционального probe не приписаны рабочему дереву. AST просмотрел 107 разрешённых исходников; 34 opaque, 14 fixture-only и 22 смешанных app/support оставлены на уровне манифеста. Режимы, файлы, AST-адреса и маршруты — разные знаменатели; нативные Windows/Linux прогоны не проводились.

В замороженном перечне 396 функций и 3216 AST-локаторов: 55 scoped proof, 423 unresolved alias, 2737 unproven и 1 physical join open (ProjectileTable `skills.rs:1720`, semantic route уже принят). Это не процент завершения и не список дефектов. Отдельно 27 физических якорей восьми владельцев, из них 26 точных registry anchors; 45 семантических membership маршрутов и 2 role-only, без двойного подсчёта делегатов. Для прежнего Boss-конструктора `bosses.rs:70` receipt есть, но этот локатор его заново не связал. Двенадцать отрицательных контролей соединений/границ отвергли подмены, независимое считывание подтвердило хеши.

129 физических колонок / 94 набора, отдельный Acid scalar, 382 локально классифицированных macro sites / 79 opaque и declared-only VisibleMobs сохраняются в пределах старых свидетельств; opaque реализации и тела fixture-деклараций не обходились, игровые тесты не запускались. §123 остаётся открыт: общий typed World-read/write/structural gate, нативная матрица и постоянная утилита с запуском из CI не приняты. Следующие пакеты: механическое объединение структурных owners/делегатов, типизированные цепочки borrow с поимённым ручным остатком, отдельная интеграция утилиты и CI.

### S01.3: сверка физических владельцев и делегатов, пакет 1 (частично)

В изолированной сверке разобраны два старых разрыва склейки и 12 кандидатов, без новых писателей и без изменений игрового порядка. Для `skills.rs:1720` уже подтверждённый семантический маршрут `P1.skills.ranged` (`pr@now`) → `P7.skills.ranged` (`authority.proj.spawn`) получил недостающий физический якорь в реестре: 4/5 → 5/5 физических привязок ProjectileTable при прежних 5/5 семантических. `bosses.rs:70` связан с существующим якорем через типизированный `BossRoster` → `BossTable` → `FromIterator<BossPlayerState>`: это свежее построение с исходным порядком, не ещё один join. Из прежних 27 физических ключей и 45 семантических маршрутов плюс 2 роль-only ни один не добавлен; физические ключи и семантические маршруты считаются отдельно.

Из 12 кандидатов: 3 authored записи сенсорного корпуса относятся к изолированному диагностическому World; 7 внутренних вызовов относятся к уже типизированным операциям владельца; `world.rs:474` делегирует тому же BossTable push `:101`. `world.rs:728` действительно добавляет одиночный Gem после назначения ID, но в проверенной области есть только статически подтверждённые QA/test callers. Обычный игровой вход не доказан; это открытая строка, не алиас batch `:741` и не новый авторитетный проход. Непрозрачные реализации не исследовались.

Строгая CLI-проверка исправления якоря дала stock exit 1 / candidate exit 0; отдельно подтверждены прежние 18 локальных ворот на каждой паре документов. В сравнении P1 все системные строки, маски и порядок неизменны; это проверка эквивалентности входов к сохранённой модели, не новый замер или игровой прогон. Общий World R/W, native Windows/Linux матрица, opaque и постоянный инструмент в CI не покрыты. §123 открыт.

Девять прежних проверок владельцев и схемы выполнены на закреплённой исторической проекции карты, девять проверок World — на карте до этого append; объединённая карта не была входом этих прогонов
### S01.3: сквозная сверка алиасов, пакет 2 (частично)

Замороженный реестр 3216 исходных AST-локаторов, не список дефектов и не процент готовности: 160 подтверждены в заявленных границах, 319 остаются с неразрешённым alias, 2737 не доказаны. По цепочке отдельно добавлены 9 ECS (retain и выбранная строка Structure), 43 frame/render (включая отличие borrowed MatchView от локальных DTO) и 52 AI из фиксированных 114: Boss sensor TLS/scratch 22, Director shared primary inventory 6, seeded World 7, tick/observer boundary 5, detached MatchResult 12. Строки P1/P2 доказаны только для указанных источников и эпох, не для непрочитанных адаптеров, не для всех операций ядра и не как новый runtime proof.

Открыты 183 render, 62 AI, 31 отдельно Boss AI perk/relic, 43 core/entry. Из 62 AI отдельно перечислены 11 точных joins recorder/fold/terminal, 26 scoped routes вне текущего обычного среза и 25 sensor-audit manifest-only. В изолированном пакете actual AST CLI, deterministic independent reconstruction и отрицания сохраняют тот же набор адресов; live TOML, исходники, карта и Git не менялись при проверке. Не закрывает §123: полный World, opaque, поддерживаемый tool/CI и нативные проверки остаются отдельными.

От 56 scoped после пакета 1 добавлены 9 + 43 + 52 = 104. В render заявлены только проверенные статические потребители и декларации гостевой границы: реализация гостя и отсутствие влияния на авторитетное состояние не проверялись; тела sensor-audit не читались.

### S01.3 §123: пакет 2, P4 (core/entry), частичный статический checkpoint

- Из неизменной базы P2 `160 + 319 + 2737 = 3216` локаторов изолированно подтверждены ещё **27** строго ограниченных привязок: Soul Link (8), дальнобойные мобы (7), pickup кристаллов (4), Mob retirement (2), Acid/Holes/Hero (3), входы tick (3, включая отдельно `state-observer`). Разрез `187 + 292 + 2737 = 3216` относится к изолированному доказательству, а не к проценту готовности или выполнению целого приложения. У P4 ровно 7 обычных и 9 declaration-only локаторов остаются открытыми.
- Две детерминированные сборки входных капсул и реальные запуски изолированного AST CLI дали побайтно одинаковую сводку `60a4df02b41749def7e867c0d53a59ec194c9db0f933d520c5d3b89c7a19965a`. Независимый джойн по исходным ID/направлению доступа/точным закреплённым системам: `a6a9e9ffb9b43bfe04e1a0cca0f9d873de0218255e320b3e8325d92763133529`. Приписывать новый writer, непрозрачный feedback, runtime, повтор старых gates или полный Rust type-check нельзя: предыдущие узкие свидетельства использованы на их закреплённых проекциях; реестры и код игры не менялись, игровые тесты не запускались. P3 и его 11 локаторов не принимались. §123, интеграция инструмента/CI и широкая World-проверка остаются открытыми.


### S01.3 §123: пакет 2, render shared-carrier (частично)

- Из фиксированной корзины P1 в 66 локаторов подтверждены **24**, **42 остаются открытыми**. Базовый разрез P4 `187 + 292 + 2737 = 3216` → изолированно `211 + 268 + 2737 = 3216`; это статические привязки, не процент готовности. Уточнены Boss names/halo/revive (6), Link/revive (4), BlackHole paint (1), выбранный HUD inventory (7), счёт/активный отбор строений (4) и два разных входа minimap (2). Различены &World→RenderFrame→&MatchView, выбранная ссылка на слот и скопированное значение tension. World-FX equipment/Twin Prism, Obelisk pos/timer и остальные неподтверждённые роли не закрыты общей маской HUD.
- Два физических набора из 24 закреплённых ordinary capsules и реальные прогоны AST CLI дали одинаковые байты. Сводка `24c8d513ffc49694ad59f43aa29c558375bdd6e644515891c92f8b215c88d305`, независимый разбор всех 3216 ID/точных ролей `c89c5225c60a1e64fedf6eba52f16c429eeed485a1c8ee1a06a465fa271d2660`. Старые schema/Boss/BlackHole/Structure CLI не повторяли: использованы утверждённые свидетельства их закреплённой проекции карты и точной пары TOML. P3 и его 11 остаются открытыми, held P4/P1 не затронуты; реализация гостевого поставщика, feedback и тела тестовых оснасток не анализировались. Новых физических writers, изменений реестров или игровых прогонов нет. §123, интеграция инструмента/CI и широкая World-проверка остаются открытыми.


### S01.3 §123: пакет 2, Render inventory-row vs owned DTO (ограниченный срез)

- Отличная от 66 shared-carrier корзина: **40/40** привязок для двух поимённых обычных Boss/Director HUD маршрутов: 11 Boss и 11 Director selected slot reads, 3 копии из строки в owned ItemInspectionTarget, 2 переноса borrowed HoverTooltip, 8 чтений/переходов для tooltip/cache-key и 5 для owned ItemPanel при cache miss. &WeaponSlot из primary BossRoster/Inventory/Vec не равен owned ключу, UI интенту, карточке или caption. Viewport FnOnce выполняется на месте; PanelCache хранит ItemPanel, не ссылку и не callback. Соседний draft/options и прежний core inventory API не засчитаны.
- После изолированного shared `211 + 268 + 2737 = 3216` этот непересекающийся срез даёт изолированно `251 + 228 + 2737 = 3216`, не процент готовности. До переноса отдельных доказательств в карту квалифицированный live остаётся P4 `187 + 292 + 2737 = 3216`. В 40-й корзине остатка нет; 228 других alias ID остаются (render 119, AI 62 включая прежние 11 P3, Boss AI 31, core 16); 2737 unproven не менялись.
- Два физических набора из 22 обычных капсул, два запуска только изолированного Windows AST CLI, и независимая сверка 3216 ID. Сводка `c5b1d7bf9ac080985812ea2a1394c1008b7c7454236b51dfe18dc866ee3faf2c`, независимое доказательство `30636d1c47c809d6429ba2212aedfd23a5691491a3e465ec3992b74f0423097c`. Старые gates не повторяли: использованы exact сохранённые schema/Boss свидетельства прежней проекции карты; не утверждаются игровой/native Linux прогон, другие runtime callers, реализация guest/feedback, CI или широкий §123. Не использованы тела тестов, не сделано новых writers или изменений production/TOML, P3 не принят. §123 остаётся открытым.


**Совместный checkpoint, без повторного зачёта:** shared-carrier — **24/66** (42 открыты), inventory-row vs owned DTO — **40/40** (0 в этой корзине). Корзины не пересекаются: **24 + 40 = 64** scoped чтения/передачи, а не новые writers. Квалифицированная live-база P4 на момент доказательства: `187/292/2737`; только изолированная линия: `211/268/2737` после shared и `251/228/2737` после inventory, на тех же **3216** ID. P3 и его 11 остаются открыты. Старые gates не повторялись, native gameplay/GUI/CI, guest implementation и feedback не проверялись; **§123 открыт**.


### S01.3 §123: Render callback/scalar и отдельный профилировочный cfg

- Две непересекающиеся корзины. **Callback 10/25 подтверждены, 15 открыты**: WalkCycles Step/anchor (2), derived painter/meter width (2), Boss viewport (3), draft viewport/selected level (3). 8 modal/recipe, 6 obelisk pos.x/y после active selector, 1 world FX inventory остаются поимённо открытыми: родственный HUD/selector не доказывает их фазу.
- **Profile 16/16 только типизированное статическое source/cfg свидетельство, 0/16 принято по реестру, все 16 открыты.** Profile constructor 5, grid/fallback select 7, diagnostic oracle 3, profiled selected row 1. Проверены lease/current-view/role и 12 статических allocation-profile cfg сочетаний без тестовой ветки; не измерено фактическое выполнение веток. Отдельный diagnostic owner описан в data, но P4.F2.mob_cull намеренно регистрирует обычный линейный selector, не profile phase. Заимствования этой маски, новых writers или native/performance доказательств нет.
- Live остаётся `251 + 228 + 2737 = 3216`; новый **изолированный** разрез `261 + 218 + 2737 = 3216`, не процент. P3 и 11 локаторов не приняты; 2737 unproven кандидатов не менялись. Два запуска isolated AST CLI на 30 physically fenced capsules, сводка `57da0be3406344ac5cc7cf45e6c3c6d4cf140d0f503e6d7fe6c1c2330721cfbb`, независимые 3216 ID и checks `27b2a813167e31f9bc4c031b209c9f051555600a63435f012ece927fe9d4b0c0`. Старые gates, игра, GUI, сеть и CI не запускались; guest/opaque implementations и тела тестов не были входом. Общий §123 и поддерживаемая интеграция инструмента/CI остаются открытыми.


### S01.3 §123: пакет 2, render view-scalars и hover phase (раздельные срезы)

- **View-scalars: 12/12 scoped, 0 в остатке этой корзины.** Точный f32 аргумент ширины в 4 Codex, 4 item modal/recipe, 2 Meter и 2 Boss Vitals. Для Codex и модального досье сопоставлены прежние точные P11 anchors main.rs:1161/:1149 с неизменными source bytes и registry row; main.rs заново не разбирался. Путь Meter охватывает только отобранный обычный Actor и условный meter; Boss Vitals получает Rect.w из BossLayout.hp_bar, а не из HP, PlayerId или из row. Ветки inventory и semantic payload этих функций не зачтены этим свидетельством.
- **Hover: 12/12 наблюдений source/cfg-only, 0/12 strict, все 12 остаются открытыми.** При обычном HUD-условии HudViewport::tooltip использует краткий callback с текущим &RenderFrame/&MatchView; Boss, затем выбранная структура, затем выбранный Mob. Узкие колонки и derived grid выбирают slot до полной строки структуры/Mob; Boss slot 0 читается до proximity-теста. Финальные labels/скорость/броня отделены от shared view и fallbacks. У общей HUD-фазы нет точных отдельных полей/epoch/registry routes для этого набора, и minimap/culling не заменяют hover. Guest producer, transport, runtime/feedback не исследованы. Static Windows/Linux cfg не означает native или наблюдение запусков.
- На фиксированных **3216 candidate ID**, не процент готовности: квалифицированный live до записи 251/228/2737; изолированные предложения 261/218/2737 после callback/profiling и 273/206/2737 после view-scalars/hover. Новые продвижения раздельно **10/25 callback**, **0/16 strict diagnostic profile**, **12/12 view-scalars**, **0/12 strict hover**; все **16** diagnostic-profile и **11** P3 остаются открыты, класс 2737 не изменился. Нет новых writers, правок реестров/production, старых gate reruns или gameplay/native/GUI/CI. **§123 открыт.**
- Два отдельно материализованных fenced AST inputs дали одинаковые результаты 0be00fc2d9d3e573a73789856d24d17faba5d65c7d5569caf2ffab741539c266; независимая сверка всех ID и только доказанных переходов ddb970a759ec342ebc8be64a622f6b94befbb6a08570e85a959aefcf1f2b5100.

### S01.3 §123: что уже проверено в коде (16.12.2026, частично)

- **Схемы таблиц.** В отдельных проверках `boss_registry` сверены имена, типы и порядок 129 колонок восьми таблиц: 106 у семи `packed_table!` и 23 у `MobTable` (12 + 11). Счётчик `AcidPoolTable.next_id: usize` проверен отдельно.
- **Состав таблиц.** Отдельные прогоны `structural_membership` охватили пустой конструктор, три добавления и одно удаление у `MobTable` (12 путей вызова). У `ProjectileTable` проверены удаление по сроку жизни и четыре места добавления. У `AcidPoolTable` и `BlackHoleTable` сверены по два места изменения состава, у `GemTable` и `StructureTable` по пять. Для `BossTable` и `DirectorTable` проверены 5 и 3 связи с системами; ещё два действия затрагивают управление, а не состав строк. Это не перечень всех записей в поля.
- **Чтение и запись.** В `world_access` два обновления общего урона в `coop.rs:447,459` связаны с P1 и P7. Это два места в коде, не четыре. Утилита оставляет непроверенные обращения открытыми (`complete: false`). В `combat.rs:412` на этапе P7 сравниваются длины сетки и столбца ID мобов, не содержимое ячеек. Для подсказок Директора в Local/Host отдельно описаны десять чтений или запросов и две передачи `&MatchView`, без гостевого режима.
- **Границы новых записей.** В `P1.combat.projectiles` при обработке слота читаются `pierce: u8` и `lifetime: f32` (`combat.rs:823–824`, вход `pr@after_move`). Маски и порядок систем не меняются. Для `VisibleMobs` отмечены вызовы очистки и вставки по порядку входного итератора, а также сравнение и запись позиции (`client_projection.rs:236–239,263–264,298–301`). При сопоставлении через `zip` цикл ограничен более короткой последовательностью и не сверяет ID трека. Равенство длин, сохранение ID и соответствие всех 12 колонок не доказаны.
- **Как читать числа.** В срезе реестра с этими двумя ссылками на снаряды 2 539 ссылок на исходники у 366 систем и 1 077 связей с 94 наборами данных. Это не процент готовности. На прежней карте `6188f77d` сравнение реестра `ac06f7d9` с эталоном `ced03af6` подтвердило только чтение `kernel.director / dp@now` в `P1.combat.init` (`combat.rs:420`), не весь реестр и не новую версию карты.
- **Сборки Windows.** Списки путей `anti_vs_sim` совпали для обычной и диагностической конфигураций: 66 и 78 файлов Rust соответственно, плюс по два бинарных включения. Это наблюдения по спискам файлов, а не подтверждение полных сборок или раскрытия макросов.

[**S01.3 остаётся открытым.**](DOD_SOA_ECS_EXECPLAN.md#s01-3) Ещё нужны проверка косвенных обращений и сроков жизни данных, полный учёт записей, разбор макросов и вариантов `cfg`, проверка гостевой реализации и подключение автоматической проверки к CI.

### S01.3: 15 условных чтений мобов в персональных навыках

В `P1.skills.personal` сверены 10 чтений позиции через `radial_position`, 4 чтения стабильного ID и 1 проверка текущего HP только в ветке `InfiniteDilation` (`skills.rs:1474`). [Таблица](architecture/world-personal-mob-views.tsv) отдельно указывает заимствование и места чтения значений. Записи, P7 и оставшиеся цепочки этим пакетом не закрыты. Прежние 9 подтверждений и 2 открытые позиции по персональным навыкам не изменились.

Предыдущий снимок: **1700** позиций без свидетельства фазы. Установленный каталог: **1685** таких позиций в тех же **345** телах; **97/376** обычных тел имеют хотя бы одно свидетельство. Сверка выполнена на архивных Windows/Linux; игровые исходники и исторические результаты не менялись. [§123 / S01.3 остаётся открытым](DOD_SOA_ECS_EXECPLAN.md#s01-3).

### S01.3: три локальные ссылки на таблицу мобов

В `P1.skills.personal` сверены [три позиции `visible()`](architecture/world-personal-mob-local-views.tsv): два селектора читают позицию и текущий HP, а VampiricAura/SoulFeast читает позицию и условно копирует ID. Это шесть связей с полями, но пять уникальных связей позиции с фазой и набором данных; ни одной новой записи или связи P7. Чтение сетки толпы этим пакетом не закрыто.

По архивам Windows/Linux **1685 → 1682** позиции без подтверждения фазы в тех же **345** телах; **97/376** обычных тел имеют хотя бы одно подтверждение. Предыдущие 15 позиций и отдельный отчёт с 9 принятыми и 2 открытыми позициями сохранены. Сборка, игра и CI не запускались. [S01.3 открыт](DOD_SOA_ECS_EXECPLAN.md#s01-3).

### S01.3: шесть операций с HP сооружений

Установлены [шесть связей](architecture/world-structure-health-skills.tsv) с P1.skills.structures / kernel.structures, st@now: одно чтение и пять записей StructureTable.health, только ветка слота 0. Чтение свежего max и запись current в skills.rs:1878 учтены отдельно. Зачётов P7, RMW или удаления нет.

Подтверждённый остаток **1682 → 1676** в тех же **345** телах, в целевом теле **39 → 33**; **97/376** обычных тел имеют фазовое подтверждение, как и ранее. Проверены архивные данные Windows/Linux; игровая сборка и CI не запускались. **S01.3 (§123) открыт.**

### S01.3: два пути лечения босса при награде за обелиск

Установлены [две связи](architecture/world-boss-reward-health.tsv) с P1.combat.structure_deaths / kernel.boss.roster, bh@after_combat: чтение current/max и запись current только в вызовах combat.rs:1413:25 и :1647:9. Первая ветка требует живого босса. Вторая учитывает новый max после :1646 и не имеет отдельной проверки жизни актора. Предшествующие подтверждения :1413:49 и :1646 неизменны; семь других позиций Health и пути P7 не зачтены.

Подтверждённый остаток **1676 → 1674** в тех же **345** телах; **97/376** обычных тел имеют фазовое подтверждение. Сверены архивы Windows/Linux, игровая сборка и CI не запускались. **S01.3 (§123) открыт.**

### S01.3: чтение позиции и типа строения при поиске места алтаря

[Два чтения pos/type](architecture/world-altar-query.tsv) в src/content/structures.rs:152:19/:153:20 дают четыре условные связи с `P6.AI1.director_neural_apply` и `P6.AI1.director_fallback_apply` / `kernel.structures`. Сначала проверяется исходная координата, затем привязка к сетке, затем граница для привязанной координаты. Учитываются только посещённые живые строки, включая первую с пересечением. Нейросеть: :300 внутри `decision.should_build_altar` до расхода, :317→:278 после успешной проверки, расхода и установки таймера. Fallback :463 до расхода, максимум восемь кандидатов. Шесть других входов и оба чтения `radius` остаются HOLD; вставка и `alloc_id` не зачтены.

Остаток **1674 → 1672** в **345** телах, тел с подтверждением **97 → 98 из 376**. Сверены архивы Windows/Linux; сборка и CI не запускались. **S01.3 (§123) открыт.**

### S01.3: очередь урона, три чтения строки структуры

[Принято](architecture/world-queued-structure.tsv): три R в `P7.combat.fifo` для `StructureTable` (`combat.rs` :719:45 тип, :721:70 ID, :725:47 позиция). `authority.structure.selected_state` / `kernel.structures`. Архивная парная сверка: 1672 → 1669 в 345 телах, 98/376 без изменений. P1, Health :718, P9, записи, заимствования и буферы не зачтены. §123 и S01.3 открыты.

### S01.3: 11 чтений индекса в личных навыках

[Принято](architecture/world-personal-grid-queries.tsv): 11 условных чтений query_nearby_into в skills.rs, только P1.skills.personal, grid@retained / kernel.spatial-grid. Архивы Windows/Linux: 1669 → 1658 открытых позиций, 345 тел; 98/376 без изменений. P7.skills.weapon_scratch, сроки жизни заимствований и остальные маршруты не зачтены. §123 открыт; исходники игры и прежняя проверка пространственных эффектов не менялись.

### S01.3: headless, инициализация и результат матча

[Принято четыре прямых доступа](architecture/world-headless-terminals.tsv) в `simulation.rs`: условная запись позиции основного босса :173:15 до первого тика и три чтения :225:30, :249:33, :250:37 после штатного выхода из цикла. Только `P2.ai.headless_init` / `P2.ai.match_result`, не игровой тик. Архивы Windows/Linux: **1658 → 1654** позиций без фазового подтверждения в **345** телах; **98 → 99 из 376** обычных тел со свидетельством. В данном теле **9 → 5**; :163/:164/:228/:243/:247 и путь `sensor-ablation` остаются HOLD. **S01.3 (§123) открыт.**

### S01.3: headless, ещё четыре точные связи с владельцами

[Принято](architecture/world-headless-terminals.tsv): :163:11 запись `MatchRules` до первого тика; :228:29, :243:30 и :247:32 итоговые чтения урона, времени и максимального здоровья только основного босса. Реестр содержит четыре новые двусторонние связи; ранее подтверждённые четыре headless-доступа сохранены. По архивам Windows/Linux **1654 → 1650** открытых позиций в **345** телах, **99/376** обычных тел со свидетельством. В этом теле из прямых обращений без фазы осталась запись слота модели :164; отдельный вход :139 вне зачёта. **S01.3 (§123) открыт.**

### S01.3: создание пяти пустых таблиц World

[Принято](architecture/world-structural.tsv): `world.rs` :699/:700/:703/:704/:705 на обычных Authority open/restart и обычном headless-init. Это пять новых пустых таблиц и 15 узких фазовых привязок, а не вставка строк, очистка или продвижение ID. Сверены архивы Windows/Linux: **1650 → 1645** открытых позиций в **345** телах, **99/376** обычных тел со свидетельством, в теле `World::with_rng` **28 → 23**. **S01.3 (§123) открыт.**

### S01.3: шесть скалярных инициализаций World

[Принято](architecture/world-scope-init.tsv): `world.rs` :710/:711 (нулевые счётчики), :713 (начальный таймер `60.0`), :716 (`is_headless`: `false` при обычном открытии и перезапуске Authority, `true` при штатном headless-init), :717/:718 (отдельные поля паузы: `false` и `None` без строки, не вся пауза). Для нового мира подтверждены 6 позиций и 18 точных привязок. По архивам Windows/Linux и установленному каталогу **1645 → 1639** открытых позиций в **345** телах; **99/376** без изменений. В `World::with_rng` **17** открытых позиций, восемь прежних подтверждений сохранены. **S01.3 (§123) открыт.**

### S01.3: четыре обращения при возрождении филактерией

[Подтверждены четыре позиции](architecture/world-phylactery-four.tsv) в `apply_phylactery_revives` для `P1.combat.phylactery`: чтение флага использования, чтение максимального здоровья, запись текущего здоровья той же строки и запись `3.0` в таймер неуязвимости. Использованы существующие маски `bi/bh/bt@after_combat`. Запись флага и пути P7 в этот зачёт не входят.

По архивам Windows/Linux и установленному каталогу **1639 → 1635** открытых позиций в **345** телах; **99/376** обычных тел со свидетельством без изменений. Прежние свидетельства сохранены. **S01.3 (§123) открыт.**

### S01.3: четыре чтения при подготовке кадра репликации хостом

[Подтверждены четыре прямых чтения](architecture/world-host-replication.tsv) только для обычного Authority Host: `main.rs:842:49` вызывает `World::replication_frame` из `P2.frame.host_publish` в `P2.session.host_borrow`. Читается состояние текущего кадра после применимых команд и последнего доступного коммита, до отрисовки; пауза и кадр без нового тика допустимы. `simulation_tick`, `game_time` и `match_rules` покрывает одна новая двусторонняя связь с `kernel.core.time-and-random`; `is_network_paused` покрывает существующий `kernel.world.scope`. Остальные вызовы, `world.rs:610` и `:611`, P4 и факт отправки пакета не подтверждены этим изменением.

По парной сверке архивов Windows/Linux и чтению установленного каталога: **1635 → 1631** открытая позиция в **345** телах; **99 → 100 из 376** обычных тел имеют фазовое свидетельство. **S01.3 (§123) открыт.**

### S01.3: два чтения при предпросмотре стены

[Подтверждены два чтения](architecture/world-wall-preview-two.tsv): позиция и тип строения в `can_place_wall` при обычном предпросмотре Authority (`main.rs:901:52`). Предпросмотр использует сохранённую камеру кадра и текущий выбор установки; проверяются живые строки таблицы до первого пересечения включительно. Использована существующая связь `P4.F2.build_preview` с `kernel.structures`. Чтение радиуса `:359:26` остаётся открытым; щелчок, фактическая установка, Guest, QA и P7 вне зачёта.

По парным архивам Windows/Linux и установленному каталогу: **1631 → 1629** открытых позиций в **345** телах, **100 → 101 из 376** обычных тел имеют фазовое свидетельство. Прежние свидетельства сохранены. **S01.3 (§123) открыт.**

### S01.3: десять инициализаций времени и учёта сущностей

[Принято](architecture/world-core-init.tsv): четыре инициализации времени, правил и входного `Pcg32` (:690–:693); шесть инициализаций карт участников, множества ID, двух курсоров и накопленного урона (:688/:689/:701/:702/:708/:709). Это свежий `World` при обычном открытии, перезапуске Authority и штатном headless-init: 10 позиций, 30 точных привязок. Не зачтены последующее присваивание правил, использование генератора, выдача или резервирование ID.

По архивам Windows/Linux и установленному каталогу **1629 → 1619** открытых позиций в **345** телах, **101 из 376** обычных тел со свидетельством. В `World::with_rng` осталось **7** открытых позиций; 14 прежних подтверждений сохранены. **S01.3 (§123) открыт.**

### S01.3: пять вспомогательных инициализаций World

[Подтверждены](architecture/world-support-init.tsv) `world.rs` :694/:695 (новые сетка и поле плотности, без переиндексации или заполнения), :697/:707 (пустые списки дуг и пакетов урона, без испускания или обработки) и :712 (начальное натяжение `0.0`, без расчёта связи или воскрешения). Только обычное открытие, перезапуск Authority и штатный headless-init: 5 позиций, 15 привязок. :696 (`TickScratch`) и :715 (`boss_model = None`) остаются открытыми на всех трёх маршрутах.

По архивам Windows/Linux и установленному каталогу **1619 → 1614** открытых позиций в **345** телах; **101 из 376** обычных тел со свидетельством. В `World::with_rng` осталось **2** открытые позиции, прежние 24 подтверждения сохранены. **S01.3 (§123) открыт.**

### S01.3: 15 чтений текущего здоровья через Health::is_alive

[Подтверждены 15 чтений](architecture/world-health-alive-group.tsv) ровно поля `Health.current` в 13 телах функций. Зачёт привязан к конкретным веткам, фазам и строкам таблиц, а не ко всему компоненту здоровья. Из 36 проверенных обращений девять уже были подтверждены и не пересчитаны, девять остаются открытыми, три относятся только к QA. Чтения `max`, записи, лечение и новые права P7 или QA в этот пакет не входят.

По парной сверке архивов Windows/Linux и установленному каталогу: **1614 → 1599** открытых позиций, **345 → 344** тела с открытыми позициями, **101 → 104 из 376** обычных тел с фазовым свидетельством. **S01.3 (§123) открыт.**

### S01.3: 12 чтений размера таблицы сооружений в QA

[Подтверждены 12 точек](architecture/world-qa-structure-cardinality.tsv): 8 в Lab и 4 в Smoke. Они читают только длину первого упакованного столбца `StructureTable.id`, то есть число строк, а не значения ID или здоровье. Свидетельства ограничены отдельным QA с `qa-panel` без Iroh; обычная и тестовая конфигурации учтены отдельно. В Lab различены проверки до и после операций, причём `:889` читается только после успеха `:888`. У Smoke свои условия и моменты чтения. Изменения таблицы, уплотнение, полномочия Authority и игровой путь не подтверждались.

После сверки архивов Windows/Linux и установки осталось **1599 → 1587** открытых позиций в **344** телах; **104 из 376** обычных тел имеют фазовое свидетельство. Из 61 рассмотренной позиции 24 прежних свидетельства (22 QA Mob и 2 боевых) не пересчитывались; 25 неподтверждённых позиций остаются открытыми. **S01.3 (§123) открыт.**

### S01.3: семь точных обращений через Health::heal

Подтверждены [семь вызовов Health::heal](architecture/world-health-heal-group.tsv) в трёх функциях обычной симуляции P1. Для конкретной строки, только если вызов достигнут, метод читает `Health.current` и `Health.max`, затем записывает `Health.current`. Это не подтверждает рост здоровья, жизнеспособность, запись `max`, другие строки или права P7.

Из 23 типизированных обращений два уже учтены в наградах и повторно не считались. Ещё 14 остаются открытыми, в том числе `skills.rs:1937`: в этой фазе есть право записи, но нет требуемого разрешения чтения. После парной архивной сверки Windows/Linux и установки осталось **1580** открытых позиций вместо **1587**, **344** тела с открытыми позициями, **104 из 376** обычных тел с фазовым свидетельством. **S01.3 (§123) открыт.**

### S01.3: 14 записей в хвост очереди урона

[Подтверждены 14 типизированных вызовов](architecture/world-damage-fifo-push.tsv) в одном уже засвидетельствованном теле системы навыков. Это только добавление в хвост очереди (W) в `P1.skills.personal` по существующей маске `fifo@queued` и обратной связи `sim.combat.damage_fifo`. Ранее зарегистрированный `skills.rs:1317` не включён и не учтён этим пакетом. Пять других позиций остаются открытыми: `skills.rs:1555/:1577/:1599`, `movement.rs:394` и `observer/effect_probe.rs:23`. Это не чтение или опустошение FIFO, не изменение HP, не применение урона и не подтверждение его авторства. Новых прав P7 нет.

Сверка сохранённых архивов Windows/Linux и установленного каталога: **1580 → 1566** открытых позиций в **344** телах; у **104 из 376** обычных тел есть хотя бы одно фазовое свидетельство. **S01.3 (§123) открыт.**
