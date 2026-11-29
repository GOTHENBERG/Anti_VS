# Нативная проверка Linux и поставки Windows, шаг 02

26 ноября 2026 года. База из шага 01 имеет коммит `03b2f2bc288e1c705625d8fc9185b51f2a58a97d`. Основные изменения шага 02 сохранены в `9db6476317cde22a1717c0826302f6307e9d1992`. Локальная ветка `codex/audit-ci-02-20261126` заканчивается коммитом `cf36b01b3996e4030568e802cfae675bb9b8fd88` с настройками Linux smoke и очистки временного каталога Windows. [База шага 01](AUDIT_BASELINE_01.md)

## Проверки и публикация

- `Verify builds` работает с правами на чтение. Проверки запускаются для pull request, вручную и как зависимость `Release Build`.
- `Release Build` сохраняет прежние условия выпуска при пуше в `master` или появлении тега `v*`. После успешной приёмки на обеих ОС задача публикации получает проверенные ZIP и EXE из артефакта того же прогона. Право на запись есть только у задачи публикации.
- `rust-toolchain.toml` закрепляет Rust 1.99.0 для обоих хостов. Cargo запускается с `--locked`. В GitHub Actions выбраны образы Ubuntu 24.04 и Windows Server 2022. Windows x64 поставляется в ZIP, Linux x86_64 поддерживает сборку из исходников. Для LAN-only используется `--no-default-features`.
- Проверка Windows распаковывает архив во временный каталог, сверяет байты EXE со сборкой и хеши отслеживаемых ассетов, моделей, README и лицензии. Затем запускает `--sensor-schema` из распакованного приложения и проверяет размер полученного JSON. Команда отрабатывает до запуска окна. Это позволяет проверять ZIP на CI без графического устройства. Оконный smoke отдельно проверяет Linux под Xvfb и выполняется локально на Windows.

Файлы [проверочного workflow](../.github/workflows/ci.yml), [публикации](../.github/workflows/release.yml), [проверки Windows ZIP](../scripts/verify_windows_package.ps1) и [версии Rust](../rust-toolchain.toml).

## Воспроизведение на Linux

В отдельном чистом checkout выбранной ревизии выполнить следующие команды на Ubuntu 24.04 x86_64. На базовом коммите версия Rust указывается аргументом `+1.99.0`. Коммит шага 02 подбирает ту же версию из файла toolchain.

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libasound2-dev libgl1 libgl1-mesa-dri libglx-mesa0 libxi6 libxkbcommon0 xvfb xauth
rustup toolchain install 1.99.0 --profile minimal
pkg-config --modversion alsa
python3 scripts/validate_assets.py
cargo +1.99.0 check --locked --all-targets
cargo +1.99.0 test --locked --release
cargo +1.99.0 build --locked --release
ldd target/release/Anti_VS
alsa_config=$(mktemp)
printf '%s\n' 'pcm.!default { type null }' > "$alsa_config"
timeout 90s xvfb-run -a env LIBGL_ALWAYS_SOFTWARE=1 ALSA_CONFIG_PATH="$alsa_config" \
  ./target/release/Anti_VS --profile-live --profile-wide
rm -f "$alsa_config"
cargo +1.99.0 build --locked --release --no-default-features
```

Широкая сцена должна вывести число видимых мобов. В `ldd` должна разрешиться `libasound.so.2`, все остальные зависимости также должны разрешиться. Профиль под Xvfb проверяет запуск, шрифты, текстуры и отрисовку с программным OpenGL. На первом прогоне поток `quad-snd` завершился с panic при открытии аудиоустройства. Проверочный запуск задаёт виртуальный PCM ALSA `null` и проверяет лог на panic. Звук на физическом устройстве относится к отдельной проверке.

## Результаты прогонов

Linux запущен внутри Ubuntu 24.04.5 LTS x86_64 с ядром `6.8.0-147-generic` и четырьмя виртуальными процессорами. QEMU использовал Windows Hypervisor Platform для аппаратной виртуализации. Проверочный checkout `03b2f2b` получен из локального Git bundle. SHA-256 моделей совпали с базой Windows. SHA-256 Linux-файла `Cargo.lock` с окончаниями LF составляет `d6b255f7f3bc9e90a066c97fde0e37b7e48119d35b806d2b8cc557e1c45d8cb2`, контрольная версия содержимого закреплена общим Git blob. `pkg-config` определил ALSA `1.2.11`.

| Среда и ревизия | Проверка | Результат |
| --- | --- | --- |
| Ubuntu, `03b2f2b` | `cargo check --locked --all-targets`, ассеты | Прошли, 9 обязательных ресурсов |
| Ubuntu, `03b2f2b` | `cargo test --locked --release` | 107 прошли, 4 помечены `ignore` |
| Ubuntu, `03b2f2b` | LAN-only, сборка и release-тесты | 104 прошли, 2 помечены `ignore` |
| Ubuntu, `03b2f2b` | Оконный запуск с обеими конфигурациями и меню | На OpenGL/Xvfb отрисованы 16 156 видимых мобов в каждой конфигурации. Меню прошло инициализацию аудио через ALSA `null` и сохранило PNG 1280×720. |
| Windows, `9db6476` | Release с iroh, включая игнорируемые сценарии | 111 прошли |
| Windows, `9db6476` | Release LAN-only, включая игнорируемые сценарии | 106 прошли |
| Windows, `9db6476` | Оба ZIP и оба широких оконных профиля | В каждом пакете совпали байты 500 отслеживаемых файлов ресурсов. Из каждого EXE получена JSON-схема 437 входов. Резерв каждого PE составил 1 МиБ. |
| Ubuntu, `cf36b01` | Все команды `run` из Linux-задачи `Verify builds` | Прошли проверка целей, 107 release-тестов, линковка ALSA, оконный запуск под Xvfb и сборка LAN-only. |
| Windows, `cf36b01` | Повторная упаковка и проверка обоих ZIP | Обе сборки прошли сверку ресурсов, запуск EXE и проверку резерва 1 МиБ. Подменённый EXE вызвал ожидаемый отказ. Временные каталоги удалены после всех трёх проверок. |

Структура двух workflow прошла `actionlint 1.7.12`. Оконный профиль Linux использует Mesa и служит smoke-проверкой. Лог базовой ревизии сохранён в `C:\Anti_VS\scratch\audit-step02-linux\host-logs`, логи команд итогового workflow в `C:\Anti_VS\scratch\audit-step02-linux\host-ci-logs`, Windows в `C:\Anti_VS\scratch\audit-step02-ci\logs`.

SHA-256 EXE сверяется с архивом внутри каждой поставки. Две локальные линковки iroh дали идентичную секцию `.text` и различия в 24 байтах метаданных PE, включая отметки времени и идентификатор отладочной информации.

Хостинговая проверка GitHub Actions охватывает запуск workflow по событию, работу Actions checkout и кэша, загрузку и передачу артефакта в задачу публикации. Она остаётся условием выпуска после появления ветки в GitHub. Локально проверены команды Linux-задачи, Windows-архивы и синтаксис обоих workflow.

## Стандартный стек MSVC

На `03b2f2b` стандартный резерв подтверждён заголовками PE и фактическим размером стека. Главный поток получил 1 048 576 Б резерва и 4 096 Б начального коммита. Проверочный поток `std::thread::spawn` получил 2 097 152 Б при незаданной переменной `RUST_MIN_STACK`.

| Сценарий | Результат |
| --- | --- |
| LAN-only, отдельная сборка с пустым `CARGO_ENCODED_RUSTFLAGS`, PE без `/STACK` | 106 тестов с `--include-ignored`. Меню загрузилось с инициализацией аудио, экспорт сохранил 100 пространственных кадров. |
| iroh, копии exe из шага 01 с изменённым заголовком PE | 111 тестов с `--include-ignored`. Прошли `--bench-step4`, широкий GPU-профиль, запуск меню и экспорт 100 кадров. Изменения бинарников ограничены полями контрольной суммы и резерва стека. |

По `dumpbin /unwindinfo` пролог игрового `main` резервирует 52 888 Б, крупнейший отдельный кадр в iroh-сборке резервирует 66 120 Б в задаче Tokio. У кодека снапшотов прологи занимают 8 248 и 9 144 Б, у сенсоров Босса и Директора 968 и 1 112 Б, у прямого прохода их сетей 552 и 840 Б. Явные локальные буферы включают 8 192 Б в кодеке, 4 096 Б в маске пространственного запроса и 5 704 Б в миникарте. Размеры прологов характеризуют отдельные кадры стека. Требование `/STACK:8388608` снято после прохождения проверок со стандартным резервом.

Диагностика воспроизводится через `cargo test --locked --release --no-default-features -- --include-ignored --test-threads=1` и `cargo build --locked --release --no-default-features` из чистого checkout. Для точного повторения диагностики в ревизии `03b2f2b` задаётся пустой `CARGO_ENCODED_RUSTFLAGS`, чтобы переопределить `rustflags`. Заголовок читается `dumpbin /headers`, размеры кадров проверяются `dumpbin /unwindinfo`. Полные логи в `C:\Anti_VS\scratch\audit-step02-msvc\logs`. [Параметр `/STACK` в MSVC](https://learn.microsoft.com/en-us/cpp/build/reference/stack-stack-allocations?view=msvc-170)
