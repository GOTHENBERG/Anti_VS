# ECS-2.1. Граница симуляции и оконного клиента

**Решение для ECS-2.2, 5 декабря 2026 года.** Выделить пакет Cargo `anti_vs_sim` с библиотекой правил и консольным бинарником `anti_vs_headless`. Существующий пакет `Anti_VS` зависит от библиотеки и владеет Macroquad, аудиоустройством и сетевым сеансом. Окно и консоль вызывают одну реализацию команд и `step_match`. Ядро передаёт локальные события представления синхронно через заимствованный приёмник. Это сохраняет порядок эффектов внутри тика и позволяет обучению обходиться без их хранения.

## Что проверено на исходной сборке

HEAD `47b95eb07407fc96925af99c1a713a9076e7ad35` содержит локальные изменения. Сверены байты всех 113 файлов `src/`, а также `Cargo.toml` и `Cargo.lock`, с архивом дерева ECS-1.1 `f145b7ce8539318be28c30a2c11025e3ab796637`. Все 115 файлов совпали, состав путей тот же. [Архив и описание исходников](AUDIT_CLOSEOUT_PLAN.md#очередь-задач-для-astra-и-sol)

`cargo metadata --locked --no-deps --format-version 1` показывает единственную цель — бинарник `Anti_VS`. Команда `cargo tree --locked --no-default-features -i macroquad` даёт прямое ребро от него к `macroquad 0.4.16`. В графе также присутствуют `miniquad 0.4.11` и `quad-snd 0.2.8`. Команда `cargo tree --locked --no-default-features -e features -i glam` показывает `glam 0.27.0` с `default`, `std` и `scalar-math`. Сегодня отключение возможностей по умолчанию выбирает оконную LAN-сборку. [Манифест](../Cargo.toml) · [Фактический граф](../scratch/audit-ecs-2.1-20261205/cargo-tree-before.txt) · [Сборка LAN](../build_game.ps1)

В PowerShell из корня проекта выполнены следующие команды.

```powershell
$env:RAYON_NUM_THREADS = '8'
New-Item -ItemType Directory -Force scratch/audit-ecs-2.1-20261205 | Out-Null
cargo run --locked --release --features allocation-profile -- --audit-replay headless scratch/audit-ecs-2.1-20261205/headless.json
cargo test --locked --release --features allocation-profile replay::tests::scripted_replay_matches_each_tick_across_modes_frame_budgets_and_rayon_pools -- --exact
```

JSON побайтово совпал с `exact-replay-headless.json` из ECS-1.1. SHA-256 `773258a7e0c97cd9005f55c1f577c1c30da792050dbd24d83f83dd4a9c026e63`, шесть команд, 96 тиков, последний игровой отпечаток `0x2ebaadbb3fd6f06a`. Прошёл один выбранный тест. Он сопоставил с headless режимы local и loopback-host при трёх расписаниях кадров, на пулах 1/4/8 потоков, с VFX и без. Тест вызывает кадровый адаптер напрямую. Запуск реального окна на выделенном ядре входит в ECS-2.2. [Сверка и хеш сборки](../scratch/audit-ecs-2.1-20261205/verified.json) · [Текущий журнал](../scratch/audit-ecs-2.1-20261205/headless.json) · [Лог теста](../scratch/audit-ecs-2.1-20261205/replay-test.txt) · [Эталоны](../scratch/audit-ecs-1.1-20261204/runs/verified.json)

## Точки входа и владельцы после переноса

| Путь в текущем дереве | Что должен сделать Sol |
| --- | --- |
| `main::main → Window::from_config → run_game` | Перенести разбор `--train` (включая `--seeds`, острова и продвижение), `--control-league`, `--export-frames` / `--dump-frames` и headless-реплея в общий синхронный CLI. Сейчас первые три ветки выполняются уже внутри окна, а headless-реплей выбирается до его создания. Старые аргументы `Anti_VS` должны вызывать те же обработчики. Сборка и запуск консольного бинарника идут отдельным выбором пакета. [Диспетчер](../src/main.rs) |
| Окно, хост и гость | В `Anti_VS` остаются `get_frame_time`, камера, преобразование мыши и миникарты в мировые координаты, клавиатура, `PlayScene`, HUD и `AudioManager`. `collect_boss_player_input` и `handle_player_input` передают очищаемый ядром `BossInput`, команды и координаты. Адаптер переводит UI-роль в выбор управляемого Босса и callback политики Директора. Гость читает `ClientProjection`. [Ввод и кадровый цикл](../src/main.rs) · [Сцена](../src/play_scene.rs) |
| `apply_pending_frame_commands`, `execute_command[_inner]`, `apply_match_pause`, `apply_remote_action` | Опрашивать драйвер, подтверждать действие через `finish_remote_action` и собирать WAN-метрики в приложении. Применение игровой команды, проверку актуального `perk_offer_stamp`, защёлку рывка и результат принятия передать ядру. Сохранить порядок батча, применение паузы на границе, `World::run_authoritative` и однократное потребление рывка. Ядро принимает существующие `Command` / `PlayerAction`. Сохранить порядок вариантов serde и преобразование `NetVec2 { x, y }`. [Команды](../src/protocol/commands.rs) · [Драйвер](../src/network/driver.rs) |
| `advance_runtime_frame → step_runtime_world_tick → step_match` | Кадровый адаптер владеет накопителем и подаёт измеренное время. Работающий сетевой хост опрашивает очередь перед каждым тиком, на паузе продолжает принимать команды. Ядро сохраняет шаг 20 Гц, расписание решений Директора, обход Боссов, эффекты умений, движение, кооп-окружение, бой и воскрешения в прежнем порядке. Локальное управление Боссом включает политику Директора. При паузе или завершённом матче шаг возвращает `None`. [Часы](../src/core/time.rs) · [Тик](../src/ecs/systems/tick.rs) · [Фазы коопа](../src/ecs/systems/coop.rs) |
| `ai::trainer → run_headless_simulation_inner → step_match` | `core`, `ecs`, `content`, сенсоры, модели, обучение, лига и журнал обучения принадлежат `anti_vs_sim`. Сохранить seed мира, PCG32, порядок вызовов игрового RNG, callback и счётчики fitness. `is_headless` также выбирает последовательное движение мобов внутри матча Rayon. Выключение VFX в окне сохраняет оконный режим движения. [Тренер](../src/ai/trainer.rs) · [Матч обучения](../src/ai/simulation.rs) · [Движение](../src/ecs/systems/movement.rs) |
| `replay::Replay::{new,frame}`, `Journal::record`, `run_cli`, `run_window` | Обоим бинарникам дать общие начальное состояние с seed 202, SCRIPT и формат журнала. Headless подаёт команды сценария по порядку общему обработчику, включая Pause и Resume на границе тика 8. Сейчас даже этот режим создаёт `UdpDriver::local()`. Для local и host сохранить реальные драйверы, очередь, `advance_runtime_frame`, публикацию снимка и оконный адаптер со шрифтами, текстурами, камерой и `next_frame`. Во всех трёх режимах работает экономика Директора. В headless callback решений пуст, а роль `GameRole::Director` в local и host пропускает вызов ИИ-политики. [Реплей и состав отпечатка](../src/replay.rs) |

### Граница Cargo и снимка

В workspace оставить корневой пакет и его привычные команды запуска и упаковки. Добавить прямую зависимость ядра `glam = { version = "0.27", features = ["scalar-math"] }` с текущей версией в lockfile. Перевести на `glam::{Vec2, vec2}` импорты и полные пути в `core/{math,spatial_grid,crowd,mod}`, `ecs/{world,components,systems}`, `content/{mobs,structures}`, в ИИ (включая pathing, flow field, выход сети Директора, аудиты и тесты) и конвертерах протокола. Macroquad переэкспортирует тот же тип. Сохранить `crate::core::rand` в правилах. Оконные `Color`, палитра и типы устройств принадлежат приложению. [Мир](../src/ecs/world.rs) · [Нейросеть](../src/ai/neural_net.rs) · [Генераторы](../src/core/random.rs)

Для идентичности отпечатка дать обоим бинарникам один транспортно-независимый модуль снимка в `anti_vs_sim`. Перенести туда V1 DTO, преобразования, проверку значений и сборку `WorldSnapshot::from_frame` из заимствованного `ReplicationFrame`, включая используемый интервал отбора снарядов. Хост использует тот же builder. Кодек сжатия, UDP/iroh, обслуживание сессии и гостевая проекция остаются в `Anti_VS`. Тесты, которым нужны кодек, замороженные байты пакета и гость, запускать со стороны приложения. Реплей по-прежнему удаляет из копии снимка только `lightning_arcs` и хеширует прежний postcard-кортеж, включая инвентари, внутренние поля и предпросмотр RNG. [Построитель](../src/network/snapshot.rs) · [V1](../src/network/snapshot_v1.rs) · [Преобразования](../src/network/snapshot_projection.rs) · [Валидация](../src/network/snapshot_validation.rs)

Скомпилировать игровые модули один раз в библиотеке. При переносе проверить узкие API, которые сейчас доступны через `pub(crate)`, и тестовые фикстуры под `cfg(test)` у вызывающего пакета. Для `allocation-profile` перенести в библиотеку счётчик и `bench::audit_timing`, пробросить feature приложения и использовать один глобальный аллокатор. `bench.rs`, графические и звуковые профили могут вызывать библиотеку со стороны приложения. Аналогично пробросить `sensor-ablation`. Проверить пути двух `include_bytes!` и тестов архивных моделей после смены `CARGO_MANIFEST_DIR`. Полевые данные flow и blue noise входят в сборку правил. [Таймеры](../src/bench/audit_timing.rs) · [Аллокатор](../src/allocation_profile.rs) · [Flow field](../src/ai/flow_field.rs) · [Blue noise](../src/core/blue_noise.rs)

## Контракт событий представления

Игровые очереди урона, статусы, авторство убийств и награды остаются внутри правил. Приёмник получает уже определившийся результат. Существующий сериализуемый `protocol::events::GameEvent` объявлен отдельно, потребителей в текущем дереве у него нет. Локальный приёмник не требует изменения сетевого протокола. [Игровые пакеты урона](../src/ecs/components/combat.rs) · [Перечисление событий протокола](../src/protocol/events.rs)

1. При выполнении команды или тика передавать изменяемую ссылку на `PresentationSink`. Методы приёмника получают значение события, без доступа к изменению мира. Например, успешный рывок передаёт ID Босса, начало и конец, попадание — позицию, тип и величину урона, применение умения — вид умения и нужную геометрию. Эмитировать в тех же местах, где сейчас оформляется результат, включая команды между тиками. В обучении и headless использовать отключённый приёмник. Проверять его до подготовки чисто визуальных данных, чтобы исключить форматирование и выделения памяти на этом пути. [Рывок](../src/ecs/systems/boss_ai.rs) · [Бой](../src/ecs/systems/combat.rs)
2. Оконный приёмник владеет `PresentationState` с текстами, частицами, тряской, маркерами и очередью звуков. Он подбирает подпись, цвет и параметры разлёта, расходует только `visual_rand`. Для рывка порядок прежний — звук, две группы частиц, надпись. Сохранить порядок отложенных эффектов в `CombatScratch` и заменить его `Color` и готовые строки типом попадания и числовыми данными. Учесть прямые эмиттеры в медитации, движении, Soul Link, умениях и постройках. `AudioEvent` сейчас объявлен в `ecs/world.rs`, но системы импортируют его через `audio.rs`. Воспроизведение с `Sound`, дедупликация и звуки меню принадлежат клиенту. Сохранить действующие лимиты текста, пакетного спавна частиц и 32 звуков до опустошения очереди. [Медитация](../src/ecs/systems/meditation.rs) · [Умения](../src/ecs/systems/skills.rs) · [Постройки](../src/content/structures.rs) · [Звук](../src/audio.rs)
3. Сигнал старения локальных эффектов подавать в существующей точке `movement::update_movement → age_local_effects(dt)`. Частицы от рывка и частицы от последующего боя впервые стареют в разные тики. При нескольких тиках за кадр оконный адаптер обрабатывает результат каждого шага до следующего. Реплей считывает число частиц, тексты, тряску, дуги и очередь звуков в момент `Journal::record`. Реальная игра отдаёт накопленные звуки `AudioManager` после успешного тика. События команды на паузе сохраняют прежний момент показа и воспроизведения. При перезапуске сцены создаётся новое состояние эффектов. [Движение](../src/ecs/systems/movement.rs) · [Кадровый цикл](../src/main.rs)
4. Два следа уже попадают в V1. Сохранить единственную нейтральную запись `(start, end, remaining)` для чтения рендером и сетью. Дуги создаются только при `presentation_enabled()`, стареют внутри движения, снимок берёт последние 256. `death_ray_active` записывается у конкретного Босса даже в headless и при подавленных VFX, стареет перед проверкой, жив ли Босс. Урон луча и прыжков молнии всегда рассчитывается в ядре. Оставить начальные 0,22/0,28 с и существующий отсчёт у гостя. Локальные частицы, звук и тексты не входят в сетевой DTO. [Молния](../src/ecs/systems/combat.rs) · [Луч](../src/ecs/systems/skills.rs) · [Снимок](../src/network/snapshot.rs) · [Гостевые следы](../src/network/client_effects.rs)

Для записи тика передавать в общий журнал два значения. Игровую запись строит библиотека из мира и `TickSummary`. Запись представления того же тика поставляет адаптер после обработки событий. Окно снимает её со своего состояния эффектов и опустошает накопленные звуки. Консоль формирует запись с теми же полями и нулевыми счётчиками. Так сохраняются массив `presentation` длиной 96 и возможность сравнить старый JSON поле в поле. [Текущий формат журнала](../src/replay.rs)

## Приёмка Sol после реализации ECS-2.2

Имена `anti_vs_sim` и `anti_vs_headless` ниже относятся к целевому workspace. Выполнять блоки в одной сессии PowerShell из корня проекта. Первый проверяет автономный граф пакета вместе с зависимостями сборки и тестов. Затем собирает и испытывает библиотеку и консоль. Для проверки клиентских интеграционных тестов включить оба пакета в запуск Cargo.

```powershell
$ErrorActionPreference = 'Stop'
function Invoke-Cargo {
    & cargo @args
    if ($LASTEXITCODE -ne 0) { throw "cargo $args ($LASTEXITCODE)" }
}
$env:RAYON_NUM_THREADS = '8'
$out = (New-Item -ItemType Directory -Path ("scratch/ecs-2.2-" + [guid]::NewGuid())).FullName
$manifest = (Resolve-Path Cargo.toml).Path
foreach ($flags in '--no-default-features', '--all-features') {
    $graph = Invoke-Cargo tree --locked -p anti_vs_sim $flags -e 'normal,build,dev' --prefix none
    $graph | Set-Content -Encoding utf8 (Join-Path $out "tree$flags.txt")
    $found = $graph | Select-String '^(macroquad|miniquad|quad-snd|quad-rand) v'
    if ($found) { throw "Оконная зависимость в anti_vs_sim $flags — $found" }
}
Invoke-Cargo build --locked --release -p anti_vs_sim --no-default-features --lib --bin anti_vs_headless
Invoke-Cargo test --locked --release -p anti_vs_sim --no-default-features --lib
Invoke-Cargo check --locked -p anti_vs_sim --all-features --all-targets
Invoke-Cargo test --locked --release --workspace
Invoke-Cargo build --locked --release -p Anti_VS --no-default-features
```

Проверить обычный `--train` в новом рабочем каталоге, чтобы кандидат и журнал записались в его `models/`. В библиотечных тестах сохранить `test_seeded_coevolution_reproduces_journal_and_exported_schedule`, который дважды обучает пару с одним seed и сравнивает результат и журнал.

```powershell
Push-Location $out
try {
    Invoke-Cargo run --locked --release --manifest-path $manifest -p anti_vs_sim --no-default-features --bin anti_vs_headless '--' --train 1 3 30 --seed 202 --clean --no-promote
    $journals = @(Get-ChildItem models/training_journals -Recurse -Filter 'generation-*.json')
    if ($journals.Count -ne 1) { throw 'Ожидался один журнал поколения' }
    $journal = Get-Content -Raw $journals[0].FullName | ConvertFrom-Json
    if (!$journal.complete -or $journal.config.run_seed -ne 202 -or $journal.pairings.Count -eq 0) { throw 'Обучение не прошло проверку журнала' }
} finally { Pop-Location }
```

Последний блок запускает настоящий оконный реплей и loopback-хост, каждый со включёнными и отключёнными VFX. Сравнивать все команды, игровые записи и записи представления с **соответствующим режимом** ECS-1.1. Команда сверки выводит первую отличающуюся запись. Приёмка требует пяти совпадений.

```powershell
Invoke-Cargo run --locked --release -p anti_vs_sim --no-default-features --bin anti_vs_headless '--' --audit-replay headless (Join-Path $out 'headless.json')
foreach ($mode in 'local', 'host') {
    Invoke-Cargo run --locked --release -p Anti_VS --features allocation-profile '--' --audit-replay $mode (Join-Path $out "$mode.json")
    Invoke-Cargo run --locked --release -p Anti_VS --features allocation-profile '--' --audit-replay $mode (Join-Path $out "$mode-no-vfx.json") --no-vfx
}
@'
import json, sys
from pathlib import Path
base = Path("scratch/audit-ecs-1.1-20261204/runs")
out = Path(sys.argv[1])
for mode in ("headless", "local", "host", "local-no-vfx", "host-no-vfx"):
    ref = json.loads((base / f"exact-replay-{mode}.json").read_bytes())
    got = json.loads((out / f"{mode}.json").read_bytes())
    for field in ("commands", "gameplay", "presentation"):
        expected, actual = ref[field], got[field]
        for index, (a, b) in enumerate(zip(expected, actual)):
            if a != b:
                tick = a[0] if field == "commands" else a["tick"]
                sys.exit(f"{mode} {field} tick {tick} [{index}]: {a!r} != {b!r}")
        if len(actual) != len(expected):
            sys.exit(f"{mode} {field}: expected {len(expected)}, got {len(actual)}")
    print(mode, len(got["commands"]), len(got["gameplay"]), got["gameplay"][-1]["digest"])
'@ | python - $out
if ($LASTEXITCODE -ne 0) { throw 'Расхождение реплея с ECS-1.1' }
```

К записи ECS-2.2 приложить ревизию с локальными изменениями, графы Cargo, результат запуска обучения и путь к пяти журналам. Ожидаемая строка каждого режима содержит `6 96 0x2ebaadbb3fd6f06a`. Этап 2 закрывается после этих проверок на реализации.

## Результат ECS-2.2

**Этап 2 принят 5 декабря 2026 года.** Проверена рабочая копия на HEAD `47b95eb07407fc96925af99c1a713a9076e7ad35` с локальными изменениями. Хеши исходных файлов, lockfile, бинарников и результаты проверок записаны в отчёте. [Отчёт приёмки](../scratch/audit-ecs-2.2-20261205/verified.json) · [Фактические команды](../scratch/audit-ecs-2.2-20261205/commands.json)

- `anti_vs_sim` компилирует правила единожды, включая `step_match`, применение команд, обучение и построение V1 из `ReplicationFrame`. Исходники сохранили пути внутри `src/`, а `sim/Cargo.toml` задаёт отдельный пакет. Оконный адаптер передаёт приёмник эффектов при командах и тике. Он создаёт частицы, форматирует урон, выбирает цвета и расходует визуальный RNG. Некоторые события передают параметры пакетного эффекта и шаблон подписи без выделения строки. Следы V1 и поля инвентаря для HUD сохраняют текущий формат. [Манифест](../sim/Cargo.toml) · [Граница библиотеки](../src/simulation_lib.rs) · [События](../src/presentation.rs) · [Оконный приёмник](../src/window_presentation.rs)
- Автономные графы `normal,build,dev` проверены с `--no-default-features` и `--all-features`. В них отсутствуют Macroquad, miniquad, quad-snd, quad-rand, iroh и tokio. Успешно собраны автономный CLI, оконная версия с `allocation-profile` и LAN-версия. [Граф без features](../scratch/audit-ecs-2.2-20261205/tree-no-default-features.log) · [Полный граф ядра](../scratch/audit-ecs-2.2-20261205/tree-all-features.log) · [LAN](../scratch/audit-ecs-2.2-20261205/lan-build.log) · [Окно](../scratch/audit-ecs-2.2-20261205/window-build.log)
- Автономные release-тесты дали 158 успешных и 2 `ignored`. Workspace со всеми features дал 242 успешных и 16 `ignored`. Пропуски включают ручные профили, специальные сетевые стенды, публичный iroh и вспомогательный процесс теста перезапуска хоста. Проверка всех целей со всеми features прошла. CI теперь запускает тесты обоих пакетов. [Автономные тесты](../scratch/audit-ecs-2.2-20261205/standalone-tests.log) · [Тесты workspace](../scratch/audit-ecs-2.2-20261205/workspace-tests.log) · [Проверка целей](../scratch/audit-ecs-2.2-20261205/feature-check.log) · [CI](../.github/workflows/ci.yml)
- Команда `--train 1 3 30 --seed 202 --clean --no-promote` завершила 24 матча, записала полный журнал поколения с лимитом 600 тиков и сохранила кандидата в отдельном рабочем каталоге. [Лог обучения](../scratch/audit-ecs-2.2-20261205/training.log) · [Журнал поколения](../scratch/audit-ecs-2.2-20261205/accepted-training/models/training_journals/seed-00000000000000ca-23060-1796414198008750700/generation-00000001.json)
- Все пять JSON-журналов побайтово совпали с соответствующими эталонами ECS-1.1. Это 6 команд, 96 игровых тиков и 96 записей представления в каждом режиме. Последний игровой отпечаток `0x2ebaadbb3fd6f06a`. Прежний вызов `Anti_VS --audit-replay headless` дал те же байты, что и консольный бинарник. [Headless](../scratch/audit-ecs-2.2-20261205/headless.json) · [Окно](../scratch/audit-ecs-2.2-20261205/local.json) · [Хост](../scratch/audit-ecs-2.2-20261205/host.json) · [Окно без VFX](../scratch/audit-ecs-2.2-20261205/local-no-vfx.json) · [Хост без VFX](../scratch/audit-ecs-2.2-20261205/host-no-vfx.json)
