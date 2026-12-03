#![allow(dead_code)]

use macroquad::prelude::*;

mod ai;
#[cfg(feature = "allocation-profile")]
mod allocation_profile;
mod audio;
mod bench;
mod balance_audit;
mod content;
mod core;
mod ecs;
mod network;
mod protocol;
mod play_scene;
use play_scene::PlayScene;
mod replay;
mod render;

use crate::audio::AudioManager;

use crate::content::mobs::{get_squad_config, spawn_squad_perimeter};
use crate::content::structures::{
    can_place_blood_altar, can_place_wall, spawn_blood_altar, spawn_corner_obelisks,
    snap_to_build_grid, snap_altar_to_grid, try_spawn_tier_altar, try_spawn_wall,
    altar_cost, altar_cooldown, altar_tier_from_structure_type, structure_type_for_altar_tier,
    WALL_COST,
    STRUCTURE_WALL,
};
use crate::core::time::{BossDecisionInterval, FIXED_SIM_DT, FrameTickAccumulator, GameClock, MatchRules};
use crate::ecs::systems::tick::{self, BossInput};

#[derive(PartialEq, Clone, Copy, Debug)]
enum PlacementMode {
    None,
    Altar,
    Wall,
}
use crate::core::{MAP_HEIGHT, MAP_WIDTH};
use crate::ecs::world::{MAX_BOSSES, PRIMARY_BOSS_ID, PlayerId, World, valid_boss_id};
use crate::network::driver::NetworkDriver;
use crate::network::session::{GuestUpdate, UdpDriver, WindowNetwork};
use crate::protocol::commands::{Command, MatchOutcome, PlayerAction};
use crate::render::codex::draw_codex;
use crate::render::cursor::draw_overlord_cursor;
use crate::render::dossier::draw_mob_dossier;
use crate::render::font::GameFonts;
use crate::render::textures::GameTextures;
use crate::render::{renderer::render_world, ui::render_ui};

fn window_conf() -> Conf {
    Conf {
        window_title: "Reverse Survivor: The Director".to_string(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        ..Default::default()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--audit-balance") {
        if let Err(error) = balance_audit::run(std::io::stdout().lock()) {
            eprintln!("Аудит баланса — {error}");
            std::process::exit(1);
        }
        return;
    }
    let models = std::path::Path::new("models");
    let package_models = match args.get(1).map(String::as_str) {
        Some("--verify-release-models") if args.len() == 2 => Some(ai::verify_release_models(models)),
        Some("--stage-release-models") if args.len() == 3 => {
            Some(ai::stage_release_models(models, std::path::Path::new(&args[2])))
        }
        Some("--verify-release-models" | "--stage-release-models") => {
            eprintln!("Usage: --verify-release-models or --stage-release-models DIRECTORY");
            std::process::exit(2);
        }
        _ => None,
    };
    if let Some(result) = package_models {
        match result {
            Ok(generation) => println!("Release models verified: generation {generation}"),
            Err(error) => {
                eprintln!("Release models: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.iter().any(|arg| arg == "--audit-perf-snapshots") {
        bench::audit_io::run_snapshot_profile();
        return;
    }
    if let Some(profile) = args.iter().find(|arg| matches!(
        arg.as_str(), "--audit-perf-matrix" | "--audit-perf-training"
    )) {
        #[cfg(feature = "allocation-profile")]
        {
            match profile.as_str() {
                "--audit-perf-matrix" => bench::audit_matrix::run(),
                "--audit-perf-training" => bench::audit_training::run(),
                _ => unreachable!(),
            }
            return;
        }
        #[cfg(not(feature = "allocation-profile"))]
        {
            eprintln!("{profile} требует сборки с --features allocation-profile.");
            std::process::exit(2);
        }
    }
    if let Some(index) = args.iter().position(|arg| arg == "--training-schedule") {
        let Some(path) = args.get(index + 1) else {
            eprintln!("Укажите путь к журналу после --training-schedule.");
            std::process::exit(2);
        };
        if let Err(error) = ai::training_journal::export_schedule(
            std::path::Path::new(path),
            std::io::stdout().lock(),
        ) {
            eprintln!("Не удалось прочитать расписание из {path} — {error}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(index) = args.iter().position(|arg| arg == "--audit-replay") {
        replay::run_cli(&args[index + 1..]);
        return;
    }
    if args.iter().any(|arg| arg == "--sensor-schema") {
        let schema = crate::ai::sensors::sensor_schema_json();
        println!("{}", serde_json::to_string_pretty(&schema).expect("sensor schema must serialize"));
        return;
    }
    if let Some(index) = args.iter().position(|arg| arg == "--audit-sensor-corpus") {
        let Some(path) = args.get(index + 1).filter(|path| !path.starts_with("--")) else {
            eprintln!("Укажите путь к JSONL после --audit-sensor-corpus.");
            std::process::exit(2);
        };
        let include_active = args.iter().any(|arg| arg == "--audit-active-models");
        if let Err(error) = ai::sensor_audit::write_sensor_corpus(std::path::Path::new(path), include_active) {
            eprintln!("Не удалось записать корпус сенсоров в {path} — {error}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(index) = args.iter().position(|arg| arg == "--audit-fitness") {
        let (Some(report), Some(previous)) = (args.get(index + 1), args.get(index + 2))
        else {
            eprintln!("Укажите путь к JSON-отчёту и каталог предыдущей пары после --audit-fitness.");
            std::process::exit(2);
        };
        let default_threads = std::thread::available_parallelism().map_or(1, usize::from).min(8);
        let threads = match args.get(index + 3) {
            None => default_threads,
            Some(text) => match text.parse::<usize>() {
                Ok(count) if count > 0 => count,
                _ => {
                    eprintln!("Число потоков после каталога должно быть положительным целым числом.");
                    std::process::exit(2);
                }
            },
        };
        if let Err(error) = ai::fitness_audit::run_fitness_audit(
            std::path::Path::new(report), std::path::Path::new(previous), threads,
        ) {
            eprintln!("Аудит fitness завершился с ошибкой — {error}");
            std::process::exit(1);
        }
        return;
    }
    #[cfg(feature = "sensor-ablation")]
    if let Some(index) = args.iter().position(|arg| arg == "--audit-sensor-ablation") {
        let Some(path) = args.get(index + 1).filter(|path| !path.starts_with("--")) else {
            eprintln!("Укажите путь к JSON после --audit-sensor-ablation.");
            std::process::exit(2);
        };
        let default_threads = std::thread::available_parallelism().map_or(1, usize::from).min(8);
        let threads = match args.get(index + 2) {
            None => default_threads,
            Some(text) => match text.parse::<usize>() {
                Ok(count) if count > 0 => count,
                _ => {
                    eprintln!("Число потоков после пути должно быть положительным целым числом.");
                    std::process::exit(2);
                }
            },
        };
        if let Err(error) = ai::sensor_ablation::run_sensor_ablation(std::path::Path::new(path), threads) {
            eprintln!("Абляция сенсоров завершилась с ошибкой — {error}");
            std::process::exit(1);
        }
        return;
    }
    #[cfg(not(feature = "sensor-ablation"))]
    if args.iter().any(|arg| arg == "--audit-sensor-ablation") {
        eprintln!("--audit-sensor-ablation требует сборки с --features sensor-ablation.");
        std::process::exit(2);
    }
    let mut config = window_conf();
    if args.iter().any(|arg| arg == "--profile-live-matrix") {
        config.window_resizable = false;
    }
    macroquad::Window::from_config(config, run_game(args));
}

async fn run_game(args: Vec<String>) {
    if let Some(index) = args.iter().position(|arg| arg == "--audit-network-live") {
        let Some(output) = args.get(index + 1).filter(|arg| !arg.starts_with("--")) else {
            eprintln!("Usage: --audit-network-live REPORT.jsonl");
            std::process::exit(2);
        };
        if let Err(error) = bench::network_live::run(std::path::Path::new(output)).await {
            eprintln!("Live network acceptance: {error}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(index) = args.iter().position(|arg| arg == "--profile-live-matrix") {
        #[cfg(feature = "allocation-profile")]
        {
            let Some(output) = args.get(index + 1).filter(|arg| !arg.starts_with("--")) else {
                eprintln!("Укажите путь к отчёту после --profile-live-matrix.");
                std::process::exit(2);
            };
            let recorder = crate::render::gl_metrics::Recorder::install();
            if let Err(error) = bench::live_matrix::run(std::path::Path::new(output), recorder.as_ref()).await {
                eprintln!("Не удалось записать матрицу рендера — {error}");
                std::process::exit(1);
            }
            return;
        }
        #[cfg(not(feature = "allocation-profile"))]
        {
            let _ = index;
            eprintln!("--profile-live-matrix требует сборки с --features allocation-profile.");
            std::process::exit(2);
        }
    }
    if args.iter().any(|arg| arg == "--audit-perf-audio") {
        bench::audit_io::run_audio_profile().await;
        return;
    }
    if args.iter().any(|arg| arg == "--profile-allocations") {
        #[cfg(feature = "allocation-profile")]
        bench::run_allocation_profile();
        #[cfg(not(feature = "allocation-profile"))]
        eprintln!("--profile-allocations requires a build with --features allocation-profile");
        return;
    }
    // Бенчмарк Шага 4: Dense Linked vs CSR на полном 20 Гц тике + профиль сетевого трафика (без GUI)
    if args.iter().any(|a| a == "--bench-step4") {
        bench::run_step4_benchmarks();
        return;
    }

    // Оценка политик на фиксированной Контрольной Лиге
    if args.iter().any(|a| a == "--control-league") {
        crate::ai::trainer::run_control_league_cli(args.iter().any(|a| a == "--holdout"));
        return;
    }

    // Экспорт реального лога пространственных кадров (spatial frames) из headless-симуляции
    // Supports: --export-frames [duration_per_match] [out_path]
    if let Some(pos) = args.iter().position(|a| a == "--export-frames" || a == "--dump-frames") {
        let duration = args.get(pos + 1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(90.0);
        let out_path = args.get(pos + 2).cloned().unwrap_or_else(|| "data/headless_frames.json".to_string());
        export_frames_cli(duration, &out_path);
        return;
    }

    // Режим автономного со-эволюционного обучения ботов (Self-Play Training)
    // Supports --train [generations] [population] [duration] [--bosses N] [--think-ms 50..200] [--clean / --reset]
    //          [--seed U64] [--seeds s1,s2,...] [--force-promote] [--island NAME] [--exchange PATH] [--migrate-every N].
    if let Some(pos) = args.iter().position(|a| a == "--train") {
        let generations = args.get(pos + 1).and_then(|s| s.parse().ok()).unwrap_or(8);
        let population = args.get(pos + 2).and_then(|s| s.parse().ok()).unwrap_or(8);
        let boss_count = args.iter()
            .position(|arg| arg == "--bosses" || arg == "--boss-count")
            .and_then(|idx| args.get(idx + 1))
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(1);
        let reset = args.iter().any(|a| a == "--clean" || a == "--reset");
        let force_promote = args.iter().any(|a| a == "--force-promote");
        let allow_promotion = !args.iter().any(|a| a == "--no-promote");
        let single_seed = args
            .iter()
            .position(|a| a == "--seed")
            .and_then(|idx| args.get(idx + 1))
            .and_then(|v| v.parse::<u64>().ok());
        let multi_seeds: Option<Vec<u64>> = args
            .iter()
            .position(|a| a == "--seeds")
            .and_then(|idx| args.get(idx + 1))
            .map(|raw| {
                raw.split(',')
                    .filter_map(|s| s.trim().parse::<u64>().ok())
                    .collect::<Vec<u64>>()
            })
            .filter(|v| !v.is_empty());
        let training_think_interval = args
            .iter()
            .position(|a| a == "--think-ms")
            .and_then(|idx| args.get(idx + 1))
            .and_then(|value| value.parse::<f32>().ok())
            .map(BossDecisionInterval::from_millis)
            .unwrap_or(BossDecisionInterval::DEFAULT);

        // Настройки островной модели распределённого обучения (Island Model)
        let island_name = args
            .iter()
            .position(|a| a == "--island")
            .and_then(|idx| args.get(idx + 1))
            .cloned()
            .unwrap_or_else(|| "local".to_string());
        let exchange_dir = args
            .iter()
            .position(|a| a == "--exchange" || a == "--island-dir")
            .and_then(|idx| args.get(idx + 1))
            .map(std::path::PathBuf::from)
            .or_else(|| {
                // Если указан остров, но не указана папка обмена, используем models/islands
                if island_name != "local" {
                    Some(std::path::PathBuf::from("models/islands"))
                } else {
                    None
                }
            });
        let migrate_every = args
            .iter()
            .position(|a| a == "--migrate-every" || a == "--migrate-interval")
            .and_then(|idx| args.get(idx + 1))
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(10);
        let island_config = crate::ai::trainer::IslandConfig {
            island_name,
            exchange_dir,
            migrate_every,
        };

        // Выбор длительности раунда матчей (300 сек, 1020 сек или произвольный)
        let round_duration = if let Some(cap_pos) = args.iter().position(|a| a == "--cap" || a == "--duration") {
            args.get(cap_pos + 1).and_then(|s| s.parse::<f32>().ok())
        } else if args.iter().any(|a| a == "--300" || a == "--fast") {
            Some(300.0)
        } else if args.iter().any(|a| a == "--1020" || a == "--full") {
            Some(1020.0)
        } else {
            // Позиционный 3-й аргумент: cargo run --release -- --train 20 16 300
            args.get(pos + 3).and_then(|s| s.parse::<f32>().ok())
        };

        let result = if let Some(seeds) = multi_seeds {
            crate::ai::trainer::run_multi_seed_training_and_league(
                &seeds,
                generations,
                population,
                reset,
                round_duration,
                training_think_interval,
                boss_count,
                &island_config,
                force_promote,
                allow_promotion,
            ).map(|_| ())
        } else {
            crate::ai::trainer::run_co_evolutionary_training(
                generations,
                population,
                reset,
                round_duration,
                training_think_interval,
                boss_count,
                island_config,
                single_seed,
                allow_promotion,
            )
        };
        if let Err(error) = result {
            eprintln!("Не удалось завершить обучение — {error}");
            std::process::exit(1);
        }
        return;
    }

    let (boss_model, director_policy) = crate::ai::load_trained_models();
    let has_director_policy = director_policy.is_some();
    let director_model = director_policy.unwrap_or_default();
    let mut menu = crate::render::main_menu::MainMenu::load();
    let args: Vec<String> = std::env::args().collect();
    let host_iroh = args.iter().any(|arg| arg == "--host-iroh");
    let has_host = host_iroh || args.iter().any(|arg| arg == "--host");
    let host_boss = has_host && args.iter().any(|arg| arg == "--host-boss");
    let join_iroh = args.iter().position(|arg| arg == "--join-iroh").and_then(|index| args.get(index + 1));
    let connect_arg = args.iter().position(|arg| arg == "--connect").and_then(|index| args.get(index + 1));
    let mut game_role = if host_boss || (!has_host && (args.iter().any(|a| a == "--boss-player") || connect_arg.is_some() || join_iroh.is_some())) {
        crate::render::main_menu::GameRole::Boss
    } else {
        crate::render::main_menu::GameRole::Director
    };
    let show_main_menu_at_start = !args.iter().any(|a| {
        a == "--screenshot" || a == "--codex" || a == "--dossier" || a == "--recipe"
            || a == "--dossier-item" || a == "--settings" || a == "--pause" || a == "--boss-player"
            || a == "--host" || a == "--connect" || a == "--host-iroh" || a == "--join-iroh"
    });
    let mut show_main_menu = show_main_menu_at_start;
    let rules = if has_host {
        args.iter().position(|arg| arg == "--match-minutes")
            .and_then(|index| args.get(index + 1))
            .and_then(|value| value.parse::<f32>().ok())
            .and_then(MatchRules::from_host_minutes)
            .unwrap_or_default()
    } else { MatchRules::default() };
    let mut director_hud = crate::render::ui::DirectorHudCache::default();
    let mut boss_hud = crate::render::ui::BossHudCache::default();
    let mut net_driver = if host_iroh {
        match UdpDriver::host_iroh() {
            Ok(driver) => driver,
            Err(error) => { eprintln!("Не удалось создать iroh-комнату: {error}"); return; }
        }
    } else if has_host {
        let bind = args.iter().position(|arg| arg == "--host")
            .and_then(|index| args.get(index + 1))
            .filter(|value| !value.starts_with("--"))
            .map(String::as_str)
            .unwrap_or("0.0.0.0:45678");
        match UdpDriver::host(bind) {
            Ok(driver) => driver,
            Err(error) => { eprintln!("Could not start UDP host on {bind}: {error}"); return; }
        }
    } else if let Some(invitation) = join_iroh {
        match UdpDriver::client_iroh(invitation, menu.settings.nickname.clone(), menu.settings.skin) {
            Ok(driver) => driver,
            Err(error) => { eprintln!("Не удалось принять приглашение iroh: {error}"); return; }
        }
    } else if let Some(address) = connect_arg {
        let Ok(address) = address.parse() else {
            eprintln!("Invalid --connect address; expected an IP address such as 26.12.34.56:45678");
            return;
        };
        match UdpDriver::client(address, menu.settings.nickname.clone(), menu.settings.skin) {
            Ok(driver) => driver,
            Err(error) => { eprintln!("Could not start UDP client: {error}"); return; }
        }
    } else {
        UdpDriver::local()
    };
    if host_boss {
        net_driver.reserve_primary_boss();
    }
    let mut net_driver = match WindowNetwork::start(net_driver) {
        Ok(session) => session,
        Err(error) => { eprintln!("Не удалось запустить сетевую сессию: {error}"); return; }
    };
    let mut network_label = String::new();
    let mut scene = PlayScene::new(net_driver.is_network_client(), &menu.settings, game_role, rules, boss_model.as_ref());
    let mut clock = scene.clock();
    let mut invitation_copied_until = 0.0;
    let fonts = GameFonts::load();
    let textures = GameTextures::load().await;
    if args.iter().any(|a| a == "--profile-live") {
        bench::run_live_frame_profile(&fonts, &textures).await;
        return;
    }
    let mut audio = AudioManager::load().await;
    if args.iter().any(|arg| arg == "--package-smoke") {
        if boss_model.is_none() || !has_director_policy
            || fonts.heading_font.is_none() || fonts.text_font.is_none()
            || textures.skeleton.is_none() || textures.floor_dungeon_plain.is_none()
            || audio.playlist.is_empty()
        {
            eprintln!("Packaged game initialization failed");
            std::process::exit(1);
        }
        set_default_camera();
        clear_background(BLACK);
        menu.draw(&fonts);
        next_frame().await;
        let center = scene.focus().boss_pos;
        let zoom = 0.95;
        clear_background(BLACK);
        set_camera(&Camera2D {
            target: center,
            zoom: Vec2::splat(2.0 * zoom) / vec2(screen_width(), screen_height()),
            ..Default::default()
        });
        render_world(&scene.render_frame(), &fonts, &textures, center, zoom);
        set_default_camera();
        next_frame().await;
        println!("Packaged game rendered menu and arena");
        return;
    }
    let auto_screenshot = std::env::args().any(|a| a == "--screenshot");
    let auto_codex = std::env::args().any(|a| a == "--codex");
    let auto_dossier = std::env::args().any(|a| a == "--dossier");
    let auto_recipe = std::env::args().any(|a| a == "--recipe" || a == "--dossier-item");
    let auto_settings = std::env::args().any(|a| a == "--settings" || a == "--pause");
    let mut is_paused = auto_settings;
    let mut sim_accumulator = FrameTickAccumulator::default();
    let mut frame_commands = Vec::new();
    let mut latched_boss_dash = false;
    let mut boss_death_sound_played = false;

    // Скрываем стандартный системный курсор мыши (заменяем демонической дланью Повелителя)
    show_mouse(show_main_menu || game_role == crate::render::main_menu::GameRole::Boss);

    // Камера свободной навигации по большой карте
    let mut cam_pos = scene.focus().boss_pos;
    let mut cam_zoom: f32 = 0.95;
    let mut follow_boss = true;
    let mut show_codex = auto_codex;
    let mut codex_tab: usize = std::env::args()
        .position(|a| a == "--codex-tab")
        .and_then(|idx| std::env::args().nth(idx + 1))
        .and_then(|val| val.parse().ok())
        .unwrap_or(0);
    let mut frame_count = 0;

    let mut last_mouse_pos = Vec2::from(mouse_position());
    let mut is_dragging_map = false;
    let mut placement_mode = PlacementMode::None;
    let mut selected_altar_tier = 1u8;
    let mut active_dossier_tier: Option<u8> = if auto_dossier { Some(1) } else { None };
    let mut opened_dossier_from_codex = false;
    let mut active_item_inspection: Option<crate::render::item_dossier::ItemInspectionTarget> = if auto_recipe {
        Some(crate::render::item_dossier::ItemInspectionTarget::Weapon(crate::ecs::components::inventory::WeaponType::NetherBlaze, 8, 0))
    } else {
        None
    };
    let mut opened_item_from_codex = false;

    // Запуск динамичного джазового / симфонического плейлиста (со случайного трека)
    if !auto_screenshot && !auto_codex && !auto_dossier && !auto_recipe && !auto_settings {
        audio.shuffle_start();
    }

    loop {
        let elapsed_frame_secs = get_frame_time();
        let frame_dt = elapsed_frame_secs.min(0.25);
        frame_count += 1;
        let current_mpos = Vec2::from(mouse_position());
        let mouse_delta = current_mpos - last_mouse_pos;

        if !show_main_menu
            && game_role == crate::render::main_menu::GameRole::Director
            && (is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl))
        {
            let page_offset = if let Some(director) = scene.view().directors.first() {
                director.mob_page * 8
            } else {
                0
            };
            let altar_tier_key = [
                (KeyCode::Q, 1 + page_offset),
                (KeyCode::W, 2 + page_offset),
                (KeyCode::E, 3 + page_offset),
                (KeyCode::R, 4 + page_offset),
                (KeyCode::A, 5 + page_offset),
                (KeyCode::S, 6 + page_offset),
                (KeyCode::D, 7 + page_offset),
                (KeyCode::F, 8 + page_offset),
            ];
            if let Some((_, tier)) = altar_tier_key.iter().find(|(key, tier)| {
                *tier <= crate::content::structures::MAX_ALTAR_TIER && is_key_pressed(*key)
            }) {
                selected_altar_tier = *tier;
                placement_mode = PlacementMode::Altar;
                let mob_name = crate::content::mobs::get_squad_config(selected_altar_tier).name;
                scene.add_floating_text(
                    scene.focus().boss_pos,
                    format!("Выбран алтарь тира {} ({})", selected_altar_tier, mob_name),
                    GOLD,
                    1.1,
                );
            }
        }

        if show_main_menu {
            if let Some(action) = menu.draw(&fonts) {
                let launch: Result<_, String> = match action {
                    crate::render::main_menu::MenuAction::Local(role) => {
                        Ok((role, UdpDriver::local(), MatchRules::default()))
                    }
                    crate::render::main_menu::MenuAction::Host { bind_address, rules } => {
                        UdpDriver::host(&bind_address)
                            .map(|driver| (crate::render::main_menu::GameRole::Director, driver, rules))
                            .map_err(|error| format!("Не удалось создать игру на {bind_address}: {error}"))
                    }
                    crate::render::main_menu::MenuAction::Join { address } => {
                        match address.parse() {
                            Ok(host) => UdpDriver::client(host, menu.settings.nickname.clone(), menu.settings.skin)
                                .map(|driver| (crate::render::main_menu::GameRole::Boss, driver, MatchRules::default()))
                                .map_err(|error| format!("Не удалось подключиться к {address}: {error}")),
                            Err(_) => Err("Нужен адрес хоста в формате IP:порт, например 26.12.34.56:45678.".to_string()),
                        }
                    }
                    crate::render::main_menu::MenuAction::HostIroh { role, rules } => {
                        UdpDriver::host_iroh()
                            .map(|mut driver| {
                                if role == crate::render::main_menu::GameRole::Boss {
                                    driver.reserve_primary_boss();
                                }
                                (role, driver, rules)
                            })
                            .map_err(|error| format!("Не удалось создать iroh-комнату: {error}"))
                    }
                    crate::render::main_menu::MenuAction::JoinIroh { invite } => {
                        UdpDriver::client_iroh(&invite, menu.settings.nickname.clone(), menu.settings.skin)
                            .map(|driver| (crate::render::main_menu::GameRole::Boss, driver, MatchRules::default()))
                            .map_err(|error| format!("Не удалось подключиться: {error}"))
                    }
                };

                let launch = launch.and_then(|(role, driver, rules)| {
                    WindowNetwork::start(driver).map(|session| (role, session, rules)).map_err(|error| error.to_string())
                });
                match launch {
                    Ok((role, driver, rules)) => {
                        net_driver = driver;
                        invitation_copied_until = 0.0;
                        game_role = role;
                        show_main_menu = false;
                        scene = PlayScene::new(net_driver.is_network_client(), &menu.settings, role, rules, boss_model.as_ref());
                        clock = scene.clock();
                        sim_accumulator.reset();
                        latched_boss_dash = false;
                        cam_pos = scene.focus().boss_pos;
                        follow_boss = true;
                        placement_mode = PlacementMode::None;
                        audio.shuffle_start();
                        show_mouse(game_role == crate::render::main_menu::GameRole::Boss);
                    }
                    Err(error) => menu.set_notice(error),
                }
            }
            if std::env::args().any(|a| a == "--menu-screenshot") && frame_count >= 10 {
                get_screen_data().export_png("screenshot_menu.png");
                break;
            }
            last_mouse_pos = current_mpos;
            next_frame().await;
            continue;
        }

        if let PlayScene::Guest(view) = &mut scene {
            let update = net_driver.lock().service_guest_frame(view, &mut frame_commands);
            if update != GuestUpdate::Unchanged {
                clock = GameClock::from_ticks(view.simulation_tick, view.match_rules);
                if update == GuestUpdate::Baseline {
                    follow_boss = true;
                    boss_death_sound_played = false;
                    is_dragging_map = false;
                }
                if view.is_network_paused && !show_codex && active_item_inspection.is_none() && active_dossier_tier.is_none() {
                    is_paused = true;
                } else if !view.is_network_paused && view.pause_initiator.is_none() {
                    is_paused = false;
                }
            }
            if !view.ready() {
                if auto_screenshot { frame_count = 0; }
                set_default_camera();
                clear_background(BLACK);
                network_label.clear();
                network_label.push_str(net_driver.lock().network_label());
                fonts.draw_heading(&network_label, 24.0, 52.0, 16.0, WHITE);
                fonts.draw_text("Esc — в меню", 24.0, 84.0, 16.0, GRAY);
                if is_key_pressed(KeyCode::Escape) {
                    net_driver = WindowNetwork::local();
                    show_main_menu = true;
                    show_mouse(true);
                }
                last_mouse_pos = current_mpos;
                next_frame().await;
                continue;
            }
        }

        if std::env::args().any(|a| a == "--boss-levelup") && frame_count == 10 && let PlayScene::Authority(world) = &mut scene {
            world.bosses[0].pending_level_ups = 1;
            world.bosses[0].perk_offer_id = world.bosses[0].perk_offer_id.wrapping_add(1);
            world.bosses[0].level_up_options = Some(crate::ecs::systems::boss_ai::generate_perk_choices(&world.bosses[0].boss_inventory));
        }

        if auto_screenshot && frame_count == 10 && let PlayScene::Authority(world) = &mut scene {
            world.bosses[0].boss_inventory.weapons.push(crate::ecs::components::inventory::WeaponSlot {
                kind: crate::ecs::components::inventory::WeaponType::NetherBlaze,
                level: 8,
                cooldown_timer: 0.0,
                base_cooldown: 0.5,
                damage: 48.0,
                is_evolved: true,
                limit_break_level: 0,
                bonus_projectiles: 0,
            });
            world.bosses[0].boss_inventory.weapons.push(crate::ecs::components::inventory::WeaponSlot {
                kind: crate::ecs::components::inventory::WeaponType::HolyHammer,
                level: 3,
                cooldown_timer: 0.0,
                base_cooldown: 1.2,
                damage: 35.0,
                is_evolved: false,
                limit_break_level: 0,
                bonus_projectiles: 0,
            });
            world.bosses[0].boss_inventory.weapons.push(crate::ecs::components::inventory::WeaponSlot {
                kind: crate::ecs::components::inventory::WeaponType::ThunderOrb,
                level: 2,
                cooldown_timer: 0.0,
                base_cooldown: 1.0,
                damage: 25.0,
                is_evolved: false,
                limit_break_level: 0,
                bonus_projectiles: 0,
            });
            world.bosses[0].boss_inventory.passives.push(crate::ecs::components::inventory::PassiveSlot {
                kind: crate::ecs::components::inventory::PassiveType::GiantHeart,
                level: 3,
            });
            world.bosses[0].boss_inventory.passives.push(crate::ecs::components::inventory::PassiveSlot {
                kind: crate::ecs::components::inventory::PassiveType::LightArmor,
                level: 2,
            });
            world.bosses[0].boss_inventory.passives.push(crate::ecs::components::inventory::PassiveSlot {
                kind: crate::ecs::components::inventory::PassiveType::CrimsonHeartstone,
                level: 1,
            });
            world.bosses[0].boss_inventory.passives.push(crate::ecs::components::inventory::PassiveSlot {
                kind: crate::ecs::components::inventory::PassiveType::EagleScope,
                level: 4,
            });

            spawn_squad_perimeter(world, 1);
            spawn_squad_perimeter(world, 3);
            spawn_squad_perimeter(world, 6);
            spawn_squad_perimeter(world, 7);
            spawn_squad_perimeter(world, 8);

            // Спавним отряды в радиусе слышимости джаза (240-320px) для демонстрации подтанцовки
            crate::content::mobs::spawn_squad_at_dist(world, 1, 230.0);
            crate::content::mobs::spawn_squad_at_dist(world, 2, 310.0);
        }

        // Переключение звука по M
        if is_key_pressed(KeyCode::M) {
            audio.toggle_mute();
        }

        let my_player_id = net_driver.assigned_player_id().unwrap_or(if game_role == crate::render::main_menu::GameRole::Director { 0 } else { 1 });

        // Инфернальный кодекс по I
        if is_key_pressed(KeyCode::I) {
            if active_item_inspection.is_some() {
                active_item_inspection = None;
                if opened_item_from_codex {
                    show_codex = true;
                    opened_item_from_codex = false;
                } else {
                    show_codex = false;
                }
                audio.handle_event(crate::audio::AudioEvent::BookClose);
            } else if active_dossier_tier.is_some() {
                active_dossier_tier = None;
                if opened_dossier_from_codex {
                    show_codex = true;
                    opened_dossier_from_codex = false;
                } else {
                    show_codex = false;
                }
                audio.handle_event(crate::audio::AudioEvent::BookClose);
            } else {
                show_codex = !show_codex;
                if show_codex {
                    active_dossier_tier = None;
                    active_item_inspection = None;
                    opened_item_from_codex = false;
                    opened_dossier_from_codex = false;
                    audio.handle_event(crate::audio::AudioEvent::BookOpen);
                } else {
                    audio.handle_event(crate::audio::AudioEvent::BookClose);
                }
            }
        }
        // Закрытие окон или открытие настроек по Esc
        if is_key_pressed(KeyCode::Escape) {
            if active_item_inspection.is_some() {
                active_item_inspection = None;
                audio.handle_event(crate::audio::AudioEvent::BookClose);
                if opened_item_from_codex {
                    show_codex = true;
                    opened_item_from_codex = false;
                }
            } else if active_dossier_tier.is_some() {
                active_dossier_tier = None;
                audio.handle_event(crate::audio::AudioEvent::BookClose);
                if opened_dossier_from_codex {
                    show_codex = true;
                    opened_dossier_from_codex = false;
                }
            } else if show_codex {
                show_codex = false;
                audio.handle_event(crate::audio::AudioEvent::BookClose);
            } else {
                let target_pause = !(is_paused || scene.paused());
                request_match_pause(&mut scene, &mut *net_driver.lock(), &mut is_paused, my_player_id, target_pause);
                audio.handle_event(crate::audio::AudioEvent::UiClick);
            }
        }

        // Скриншот по F12
        if is_key_pressed(KeyCode::F12) {
            get_screen_data().export_png("screenshot.png");
        }

        // Проверка окончания матча
        let boss_team_alive = scene.view().bosses.iter().any(|b| b.boss_health.is_alive());
        let remote_outcome = net_driver.lock().authoritative_match_outcome();
        let is_game_over = match &scene {
            PlayScene::Authority(world) => tick::match_finished(world),
            PlayScene::Guest(_) => remote_outcome.is_some(),
        };
        if !boss_team_alive && !boss_death_sound_played {
            audio.handle_event(crate::audio::AudioEvent::BossDeath);
            boss_death_sound_played = true;
        }

        // Управление плейлистом: N — след. трек, P — пред. трек
        if is_key_pressed(KeyCode::N) {
            audio.next_track();
            audio.handle_event(crate::audio::AudioEvent::UiClick);
        }
        if is_key_pressed(KeyCode::P) {
            audio.prev_track();
            audio.handle_event(crate::audio::AudioEvent::UiClick);
        }

        // Быстрое переключение режима управления Боссом: [F2]
        if is_key_pressed(KeyCode::F2) {
            menu.toggle_control_scheme();
            let mode_name = match menu.settings.control_scheme {
                crate::render::main_menu::BossControlScheme::DirectKeyboard => "Режим: Только WASD + Пробел",
                crate::render::main_menu::BossControlScheme::MouseRts => "Режим: Движение на ПКМ (RTS) + 'S' Стоп",
            };
            scene.add_floating_text(scene.focus().boss_pos, mode_name.to_string(), GOLD, 1.4);
            audio.handle_event(crate::audio::AudioEvent::UiClick);
        }

        // 1. Управление камерой на большой карте: Стрелки + колесо мыши + центрирование по Пробелу (Space)
        handle_camera_input(
            &mut cam_pos,
            &mut cam_zoom,
            &mut follow_boss,
            scene.focus().boss_pos,
            frame_dt,
        );

        let screen_w = screen_width();
        let screen_h = screen_height();
        let world_cam = scene.camera(cam_pos, cam_zoom, vec2(screen_w, screen_h), follow_boss);
        cam_pos = world_cam.target;

        let is_running = !is_game_over
            && !is_paused
            && !scene.paused()
            && (net_driver.is_networked()
                || (!show_codex
                    && active_dossier_tier.is_none()
                    && active_item_inspection.is_none()
                    && scene.focus().level_up_options.is_none()));

        // 2. Сбор ввода игрока-директора -> генерация Команд
        let mut player_move_dir = Vec2::ZERO;
        let mut player_aim_dir = Vec2::ZERO;
        if is_running {
            match game_role {
                crate::render::main_menu::GameRole::Director => {
                    if let PlayScene::Authority(world) = &scene { handle_player_input(world, &mut *net_driver.lock(), &world_cam); }
                }
                crate::render::main_menu::GameRole::Boss => {
                    let dash_pressed;
                    (player_move_dir, player_aim_dir, dash_pressed) =
                        collect_boss_player_input(&menu.settings, &mut scene, &world_cam);
                    latched_boss_dash |= dash_pressed;
                    if net_driver.is_network_client() && net_driver.lock().is_network_connected() {
                        if let Some(player_id) = net_driver.assigned_player_id() {
                            net_driver.send_command(Command::BossInput {
                                player_id,
                                move_dir: player_move_dir.into(),
                                aim_dir: player_aim_dir.into(),
                                dash_pressed,
                            });
                        }
                    }
                }
            }
        }
        if !is_running && net_driver.is_network_client() && game_role == crate::render::main_menu::GameRole::Boss {
            if let Some(player_id) = net_driver.assigned_player_id() {
                net_driver.send_command(Command::BossInput {
                    player_id,
                    move_dir: Vec2::ZERO.into(),
                    aim_dir: scene.focus().boss_facing.into(),
                    dash_pressed: false,
                });
            }
        }

        if let PlayScene::Authority(world) = &mut scene
            && (!net_driver.is_networked() || !is_running) {
            apply_pending_frame_commands(world, &mut *net_driver.lock(), &mut is_paused, &mut frame_commands);
        }

        // A pause from this batch stops the frame immediately. If the frame
        // started paused (is_running == false), unpause can advance only next frame.
        if let PlayScene::Authority(world) = &mut scene && is_running && !is_paused && !world.is_network_paused {
            let mut input = BossInput { movement: player_move_dir, aim: player_aim_dir, dash: latched_boss_dash };
            advance_runtime_frame(world, &mut sim_accumulator, elapsed_frame_secs, game_role, &director_model, &mut input, |world| {
                if net_driver.is_networked() {
                    apply_pending_frame_commands(world, &mut *net_driver.lock(), &mut is_paused, &mut frame_commands);
                }
            }, |world, _| {
                clock.sync(world);
                audio.process_events(world.drain_audio_events());
            });
            latched_boss_dash = input.dash;
        } else {
            sim_accumulator.reset();
            latched_boss_dash = false;
        }
        audio.update_music(frame_dt, cam_pos, scene.focus().boss_pos);
        if net_driver.is_networked() && let PlayScene::Authority(world) = &scene {
            net_driver.lock().publish_snapshot(&world.replication_frame());
        }

        // 5. Отрисовка мира через камеру с Viewport Frustum Culling
        set_camera(&world_cam);
        let frame = scene.render_frame();
        render_world(&frame, &fonts, &textures, cam_pos, cam_zoom);

        // Призрак Структуры при интерактивном режиме установки
        if placement_mode != PlacementMode::None && let PlayScene::Authority(world) = &scene {
            draw_build_grid_overlay(cam_pos, cam_zoom, screen_w, screen_h);
            let (mx, my) = mouse_position();
            let world_cursor = world_cam.screen_to_world(Vec2::new(mx, my));

            match placement_mode {
                PlacementMode::Altar => {
                    let clamped = snap_altar_to_grid(world_cursor);
                    let can_place = can_place_blood_altar(world, clamped);
                    let border_color = if can_place { Color::new(0.2, 1.0, 0.4, 0.9) } else { Color::new(1.0, 0.2, 0.2, 0.9) };
                    let fill_color = if can_place { Color::new(0.2, 0.9, 0.4, 0.25) } else { Color::new(0.9, 0.2, 0.2, 0.25) };

                    // Честный хитбокс фундамента 100x100
                    draw_rectangle(clamped.x - 50.0, clamped.y - 50.0, 100.0, 100.0, fill_color);
                    draw_rectangle_lines(clamped.x - 50.0, clamped.y - 50.0, 100.0, 100.0, 2.5, border_color);

                    if let Some(tex) = textures.altar.as_ref() {
                        let w = 84.0;
                        let h = 108.0;
                        let tint = if can_place { Color::new(0.8, 1.0, 0.8, 0.85) } else { Color::new(1.0, 0.5, 0.5, 0.85) };
                        draw_texture_ex(tex, clamped.x - w * 0.5, clamped.y - 64.0, tint, DrawTextureParams {
                            dest_size: Some(Vec2::new(w, h)),
                            ..Default::default()
                        });
                    }
                    let cost = altar_cost(selected_altar_tier);
                    let cooldown = scene.view().directors.first().map_or(0.0, |d| d.altar_cooldown_for_tier(selected_altar_tier));
                    fonts.draw_text(
                        &format!("T{}  {} souls  CD {:.1}s", selected_altar_tier, cost as u32, cooldown),
                        clamped.x + 55.0,
                        clamped.y - 18.0,
                        15.0,
                        GOLD,
                    );
                }
                PlacementMode::Wall => {
                    let clamped = snap_to_build_grid(world_cursor);
                    let can_place = can_place_wall(world, clamped);
                    let border_color = if can_place { Color::new(0.4, 0.8, 1.0, 0.9) } else { Color::new(1.0, 0.2, 0.2, 0.9) };
                    let fill_color = if can_place { Color::new(0.2, 0.6, 0.9, 0.30) } else { Color::new(0.9, 0.2, 0.2, 0.30) };

                    draw_rectangle(clamped.x - 25.0, clamped.y - 25.0, 50.0, 50.0, fill_color);
                    draw_rectangle_lines(clamped.x - 25.0, clamped.y - 25.0, 50.0, 50.0, 2.2, border_color);

                    if let Some(tex) = textures.wall.as_ref() {
                        let tint = if can_place { Color::new(0.8, 0.9, 1.0, 0.75) } else { Color::new(1.0, 0.5, 0.5, 0.75) };
                        draw_texture_ex(tex, clamped.x - 25.0, clamped.y - 25.0, tint, DrawTextureParams {
                            dest_size: Some(Vec2::new(50.0, 50.0)),
                            ..Default::default()
                        });
                    }
                }
                PlacementMode::None => {}
            }
        }

        // 6. Отрисовка интерфейса на экране (screen-space)
        set_default_camera();
        let ui_interaction = match game_role {
            crate::render::main_menu::GameRole::Director => {
                render_ui(&frame, &clock, &fonts, cam_pos, cam_zoom, &textures, audio.is_muted, audio.get_current_track_title(), &mut director_hud)
            }
            crate::render::main_menu::GameRole::Boss => {
                crate::render::ui::render_boss_ui(&frame.state, &clock, &fonts, &textures, audio.is_muted, audio.get_current_track_title(), menu.settings.control_scheme, cam_pos, cam_zoom, &mut boss_hud)
            }
        };

        if placement_mode != PlacementMode::None {
            let banner_w = 490.0;
            let banner_h = 32.0;
            let banner_x = (screen_w - banner_w) * 0.5;
            let banner_y = 12.0;
            draw_rectangle(banner_x, banner_y, banner_w, banner_h, Color::new(0.08, 0.08, 0.16, 0.95));
            draw_rectangle_lines(banner_x, banner_y, banner_w, banner_h, 2.0, GOLD);
            let text = match placement_mode {
                PlacementMode::Altar => "УСТАНОВКА АЛТАРЯ: [ЛКМ] - Поставить | Ctrl+[Q..F] - тир страницы | [Esc] - Отмена",
                PlacementMode::Wall => "УСТАНОВКА БАРРИКАДЫ: [ЛКМ] - Поставить  |  [ПКМ / Esc] - Отмена",
                PlacementMode::None => "",
            };
            fonts.draw_heading(text, banner_x + 16.0, banner_y + 21.0, 11.5, GOLD);
        }

        if net_driver.is_networked() && scene.paused() {
            let banner_w = 540.0;
            let banner_h = 32.0;
            let banner_x = (screen_w - banner_w) * 0.5;
            let banner_y = if placement_mode != PlacementMode::None { 48.0 } else { 12.0 };
            draw_rectangle(banner_x, banner_y, banner_w, banner_h, Color::new(0.08, 0.08, 0.16, 0.95));
            draw_rectangle_lines(banner_x, banner_y, banner_w, banner_h, 2.0, GOLD);
            let who = scene.pause_initiator().unwrap_or("Игрок");
            // Процедурные колонны знака Паузы ||
            let p_bar_x = banner_x + 18.0;
            let p_bar_y = banner_y + 8.0;
            draw_rectangle(p_bar_x, p_bar_y, 4.0, 16.0, GOLD);
            draw_rectangle(p_bar_x + 7.0, p_bar_y, 4.0, 16.0, GOLD);

            let pause_banner = format!("СЕТЕВАЯ ПАУЗА  •  Инициатор: {}  •  [Esc] Снять", who);
            let tw = fonts.measure_heading(&pause_banner, 11.5).width;
            fonts.draw_heading(&pause_banner, banner_x + (banner_w - tw) * 0.5 + 8.0, banner_y + 21.0, 11.5, GOLD);
        }

        // 7. Применение выбора реликвии/перка Level-Up Босса (доступно при активном окне выбора)
        if let Some(_perk) = ui_interaction.chosen_perk {
            let choice_idx = ui_interaction.chosen_perk_index.unwrap_or(0);
            if net_driver.is_network_client() {
                if net_driver.lock().is_network_connected() {
                    if let Some(player_id) = net_driver.assigned_player_id() {
                        net_driver.send_command(Command::SelectPerk { player_id, choice_index: choice_idx });
                    }
                }
            } else if let PlayScene::Authority(world) = &mut scene {
                execute_command(world, Command::SelectPerk { player_id: my_player_id, choice_index: choice_idx });
            }
            audio.handle_event(crate::audio::AudioEvent::UiClick);
        }

        let modal_active = if net_driver.is_networked() {
            is_paused || scene.paused()
        } else {
            show_codex
                || active_dossier_tier.is_some()
                || active_item_inspection.is_some()
                || is_paused
                || scene.paused()
                || scene.focus().level_up_options.is_some()
        };

        if !modal_active {
            if ui_interaction.toggle_control_scheme {
                menu.toggle_control_scheme();
                let mode_name = match menu.settings.control_scheme {
                    crate::render::main_menu::BossControlScheme::DirectKeyboard => "Режим: Только WASD + Пробел",
                    crate::render::main_menu::BossControlScheme::MouseRts => "Режим: Движение на ПКМ (RTS) + 'S' Стоп",
                };
                scene.add_floating_text(scene.focus().boss_pos, mode_name.to_string(), GOLD, 1.4);
                audio.handle_event(crate::audio::AudioEvent::UiClick);
            }

            // Обработка интеракций из UI
            if ui_interaction.clicked_sound_toggle {
                audio.toggle_mute();
                audio.handle_event(crate::audio::AudioEvent::UiClick);
            }
            if ui_interaction.clicked_next_track {
                audio.next_track();
                audio.handle_event(crate::audio::AudioEvent::UiClick);
            }
            if ui_interaction.clicked_pause {
                let target_pause = !(is_paused || scene.paused());
                request_match_pause(&mut scene, &mut *net_driver.lock(), &mut is_paused, my_player_id, target_pause);
                audio.handle_event(crate::audio::AudioEvent::UiClick);
            }
            if ui_interaction.clicked_codex {
                show_codex = !show_codex;
                if show_codex {
                    active_dossier_tier = None;
                    active_item_inspection = None;
                    audio.handle_event(crate::audio::AudioEvent::BookOpen);
                } else {
                    audio.handle_event(crate::audio::AudioEvent::BookClose);
                }
            }
            if let Some(target) = ui_interaction.map_click_world_pos {
                cam_pos = target;
                follow_boss = false;
            }
            if let Some(tier) = ui_interaction.open_dossier_tier {
                active_dossier_tier = Some(tier);
                opened_dossier_from_codex = false;
                audio.handle_event(crate::audio::AudioEvent::BookOpen);
            }
            if let Some(target) = ui_interaction.open_item_inspection {
                active_item_inspection = Some(target);
                opened_item_from_codex = false;
                audio.handle_event(crate::audio::AudioEvent::BookOpen);
            }
            if let Some(tier) = ui_interaction.direct_summon_tier {
                if let Some(director) = scene.view().directors.first() {
                    try_summon_squad(director, tier, &mut *net_driver.lock());
                }
            }
            if let Some(tier) = ui_interaction.direct_summon_max_tier {
                if let Some(director) = scene.view().directors.first() {
                    net_driver.send_command(Command::SpawnSquadMax { director_id: director.id, tier });
                }
            }
            if let Some(grade) = ui_interaction.upgrade_grade {
                if let Some(director) = scene.view().directors.first() {
                    net_driver.send_command(Command::UpgradeDirectorGrade { director_id: director.id, grade_type: grade });
                }
            }
            if let Some(grade) = ui_interaction.upgrade_grade_max {
                if let Some(director) = scene.view().directors.first() {
                    net_driver.send_command(Command::UpgradeDirectorGradeMax { director_id: director.id, grade_type: grade });
                }
            }
            if let Some(page) = ui_interaction.set_mob_page {
                if let Some(director) = scene.view().directors.first() {
                    net_driver.send_command(Command::SetMobPage { director_id: director.id, page });
                }
            }

            if let Some(tier) = ui_interaction.altar_tier {
                selected_altar_tier = tier;
            }
            if ui_interaction.start_altar_placement {
                placement_mode = PlacementMode::Altar;
                audio.handle_event(crate::audio::AudioEvent::UiClick);
            }
            if (ui_interaction.start_wall_placement || is_key_pressed(KeyCode::B)) && !net_driver.is_network_client() {
                placement_mode = PlacementMode::Wall;
                audio.handle_event(crate::audio::AudioEvent::UiClick);
            }
        }

        // Логика перемещения карты или подтверждения установки Структуры
        if placement_mode != PlacementMode::None && let PlayScene::Authority(world) = &mut scene {
            if is_key_pressed(KeyCode::Escape) || is_mouse_button_pressed(MouseButton::Right) {
                placement_mode = PlacementMode::None;
                audio.handle_event(crate::audio::AudioEvent::UiClick);
            } else if is_mouse_button_pressed(MouseButton::Left) && !ui_interaction.is_mouse_over_ui {
                let (mx, my) = mouse_position();
                let world_click = world_cam.screen_to_world(Vec2::new(mx, my));

                match placement_mode {
                    PlacementMode::Altar => {
                        let clamped_click = snap_altar_to_grid(world_click);
                        let cost = altar_cost(selected_altar_tier);
                        let altar_type = structure_type_for_altar_tier(selected_altar_tier);
                        if can_place_blood_altar(world, clamped_click) {
                            if let Some(director) = world.directors.first() {
                                if director.points >= cost && director.altar_cooldown_for_tier(selected_altar_tier) <= 0.0 {
                                    net_driver.send_command(Command::PlaceStructure {
                                        director_id: director.id,
                                        structure_type: altar_type,
                                        pos: clamped_click.into(),
                                    });
                                    placement_mode = PlacementMode::None;
                                }
                            }
                        } else {
                            world.add_floating_text(clamped_click, "Нельзя построить здесь!".to_string(), RED, 1.2);
                        }
                    }
                    PlacementMode::Wall => {
                        let clamped_click = snap_to_build_grid(world_click);
                        if can_place_wall(world, clamped_click) {
                            if let Some(director) = world.directors.first() {
                                if director.points >= WALL_COST && director.wall_cooldown <= 0.0 {
                                    net_driver.send_command(Command::PlaceStructure {
                                        director_id: director.id,
                                        structure_type: STRUCTURE_WALL,
                                        pos: clamped_click.into(),
                                    });
                                    placement_mode = PlacementMode::None;
                                }
                            }
                        } else {
                            world.add_floating_text(clamped_click, "Нельзя построить здесь!".to_string(), RED, 1.2);
                        }
                    }
                    PlacementMode::None => {}
                }
            }
        } else {
            if is_mouse_button_pressed(MouseButton::Left) {
                if !ui_interaction.is_mouse_over_ui && !show_codex && active_dossier_tier.is_none() && active_item_inspection.is_none() && !is_paused && !is_game_over {
                    is_dragging_map = true;
                }
            }
            if is_mouse_button_down(MouseButton::Left) && is_dragging_map {
                cam_pos -= mouse_delta / cam_zoom;
                cam_pos.x = cam_pos.x.clamp(200.0, MAP_WIDTH - 200.0);
                cam_pos.y = cam_pos.y.clamp(200.0, MAP_HEIGHT - 200.0);
                follow_boss = false;
            }
            if is_mouse_button_released(MouseButton::Left) {
                is_dragging_map = false;
            }
        }
        last_mouse_pos = current_mpos;

        // 7. Отрисовка модальных окон (Кодекс, Вики-досье, Осмотр предметов/рецептов, Пауза или Завершение игры)
        if let Some(target) = active_item_inspection {
            let close = crate::render::item_dossier::draw_item_inspection_modal(target, &scene.view(), &fonts, &textures);
            if close {
                active_item_inspection = None;
                audio.handle_event(crate::audio::AudioEvent::BookClose);
                if opened_item_from_codex {
                    show_codex = true;
                    opened_item_from_codex = false;
                } else if net_driver.is_networked() {
                    request_match_pause(&mut scene, &mut *net_driver.lock(), &mut is_paused, my_player_id, false);
                }
            }
        } else if show_codex {
            if let Some(res) = draw_codex(&mut codex_tab, &fonts, &textures) {
                show_codex = false;
                match res {
                    crate::render::codex::CodexResult::MobDossier(tier) => {
                        active_dossier_tier = Some(tier);
                        opened_dossier_from_codex = true;
                        audio.handle_event(crate::audio::AudioEvent::BookOpen);
                    }
                    crate::render::codex::CodexResult::ItemInspection(target) => {
                        active_item_inspection = Some(target);
                        opened_item_from_codex = true;
                        audio.handle_event(crate::audio::AudioEvent::BookOpen);
                    }
                    crate::render::codex::CodexResult::Close => {
                        audio.handle_event(crate::audio::AudioEvent::BookClose);
                        if net_driver.is_networked() {
                            request_match_pause(&mut scene, &mut *net_driver.lock(), &mut is_paused, my_player_id, false);
                        }
                    }
                }
            }
        } else if let Some(tier) = active_dossier_tier {
            let res = draw_mob_dossier(tier, &scene.view(), &fonts, &textures);
            if res.close_requested {
                active_dossier_tier = None;
                audio.handle_event(crate::audio::AudioEvent::BookClose);
                if opened_dossier_from_codex {
                    show_codex = true;
                    opened_dossier_from_codex = false;
                } else if net_driver.is_networked() {
                    request_match_pause(&mut scene, &mut *net_driver.lock(), &mut is_paused, my_player_id, false);
                }
            }
            if res.summon_requested {
                if let Some(director) = scene.view().directors.first() {
                    try_summon_squad(director, tier, &mut *net_driver.lock());
                }
            }
        } else if (is_paused || scene.paused()) && !is_game_over {
            let action = crate::render::settings::draw_pause_settings(&fonts, &textures, &mut audio, &mut menu);
            match action {
                crate::render::settings::SettingsAction::Resume => {
                    request_match_pause(&mut scene, &mut *net_driver.lock(), &mut is_paused, my_player_id, false);
                }
                crate::render::settings::SettingsAction::Restart if !net_driver.is_network_client() => {
                    scene.restart(&mut *net_driver.lock(), &menu.settings, game_role, boss_model.as_ref());
                    clock = scene.clock();
                    sim_accumulator.reset();
                    latched_boss_dash = false;
                    cam_pos = scene.focus().boss_pos;
                    follow_boss = true;
                    is_paused = false;
                    if net_driver.is_networked() {
                        net_driver.send_command(Command::TogglePause { player_id: my_player_id, paused: false });
                    }
                    placement_mode = PlacementMode::None;
                    show_codex = false;
                    active_dossier_tier = None;
                    active_item_inspection = None;
                    opened_item_from_codex = false;
                    opened_dossier_from_codex = false;
                    boss_death_sound_played = false;
                    audio.shuffle_start();
                }
                crate::render::settings::SettingsAction::OpenCodex => {
                    is_paused = false;
                    show_codex = true;
                    active_dossier_tier = None;
                    active_item_inspection = None;
                }
                crate::render::settings::SettingsAction::MainMenu => {
                    is_paused = false;
                    sim_accumulator.reset();
                    latched_boss_dash = false;
                    if net_driver.is_networked() {
                        net_driver.send_command(Command::TogglePause { player_id: my_player_id, paused: false });
                    }
                    net_driver = WindowNetwork::local();
                    show_main_menu = true;
                    show_mouse(true);
                }
                crate::render::settings::SettingsAction::None | crate::render::settings::SettingsAction::Restart => {}
            }
        } else if is_game_over {
            let victory = remote_outcome.map_or(!boss_team_alive, |outcome| outcome == MatchOutcome::DirectorWon);
            draw_game_over(&scene, &clock, victory, &fonts);
            if is_key_pressed(KeyCode::Space) && !net_driver.is_network_client() {
                scene.restart(&mut *net_driver.lock(), &menu.settings, game_role, boss_model.as_ref());
                clock = scene.clock();
                sim_accumulator.reset();
                latched_boss_dash = false;
                cam_pos = scene.focus().boss_pos;
                follow_boss = true;
                is_paused = false;
                placement_mode = PlacementMode::None;
                show_codex = false;
                active_dossier_tier = None;
                active_item_inspection = None;
                opened_item_from_codex = false;
                opened_dossier_from_codex = false;
                boss_death_sound_played = false;
                audio.shuffle_start();
            } else if is_key_pressed(KeyCode::Escape) {
                net_driver = WindowNetwork::local();
                show_main_menu = true;
                show_mouse(true);
            }
        }

        if net_driver.is_networked() {
            let mut y = screen_h - 14.0;
            let mut draw_status = |line: &str| {
                let w = fonts.measure_heading(line, 14.0).width;
                draw_rectangle(10.0, y - 16.0, w + 16.0, 21.0, Color::new(0.04, 0.06, 0.09, 0.92));
                fonts.draw_heading(line, 18.0, y, 14.0, WHITE);
                y -= 21.0;
            };
            if let Some(code) = net_driver.invitation_code() {
                if is_key_pressed(KeyCode::F10) {
                    macroquad::miniquad::window::clipboard_set(code);
                    invitation_copied_until = get_time() + 3.0;
                }
                draw_status(if get_time() < invitation_copied_until {
                    "Приглашение скопировано"
                } else { "F10 · Скопировать приглашение" });
            }
            network_label.clear();
            network_label.push_str(net_driver.lock().network_label());
            let mut line = network_label.as_str();
            while !line.is_empty() {
                let mut start = 0;
                while fonts.measure_heading(&line[start..], 14.0).width > screen_w - 36.0 {
                    let Some(space) = line[start..].find(' ') else { break; };
                    start += space + 1;
                }
                draw_status(&line[start..]);
                line = line[..start].trim_end();
            }
        }

        // 8. Отрисовка тематичного курсора Повелителя поверх всех окон
        menu.draw_settings_notice(&fonts);
        let is_hovering = ui_interaction.is_mouse_over_ui || show_codex || active_dossier_tier.is_some() || active_item_inspection.is_some() || is_paused || scene.focus().level_up_options.is_some();
        draw_overlord_cursor(
            current_mpos,
            is_mouse_button_down(MouseButton::Left),
            is_hovering,
            get_time() as f32,
        );

        // Авто-скриншот после отрисовки кадра
        if auto_screenshot && frame_count == 60 {
            if auto_settings {
                get_screen_data().export_png("screenshot_settings.png");
            } else if auto_dossier {
                get_screen_data().export_png("screenshot_dossier.png");
            } else if auto_recipe {
                get_screen_data().export_png("screenshot_recipe.png");
            } else if auto_codex {
                get_screen_data().export_png("screenshot_codex.png");
            } else if std::env::args().any(|a| a == "--boss-levelup") {
                get_screen_data().export_png("screenshot_boss_levelup.png");
            } else if game_role == crate::render::main_menu::GameRole::Boss {
                get_screen_data().export_png("screenshot_boss_ui.png");
            } else {
                get_screen_data().export_png("screenshot.png");
            }
            std::process::exit(0);
        }

        next_frame().await;
    }
}

fn handle_camera_input(
    cam_pos: &mut Vec2,
    cam_zoom: &mut f32,
    follow_boss: &mut bool,
    boss_pos: Vec2,
    dt: f32,
) {
    let mut move_dir = Vec2::ZERO;

    if is_key_down(KeyCode::Up) {
        move_dir.y -= 1.0;
    }
    if is_key_down(KeyCode::Down) {
        move_dir.y += 1.0;
    }
    if is_key_down(KeyCode::Left) {
        move_dir.x -= 1.0;
    }
    if is_key_down(KeyCode::Right) {
        move_dir.x += 1.0;
    }

    if move_dir.length_squared() > 0.0 {
        *follow_boss = false;
        let speed = if is_key_down(KeyCode::LeftShift) { 1600.0 } else { 850.0 };
        *cam_pos += move_dir.normalize() * (speed * dt / *cam_zoom);
    }

    // Центрирование камеры на боссе: Пробел (Space)
    if is_key_pressed(KeyCode::Space) {
        *follow_boss = true;
    }

    if *follow_boss {
        *cam_pos = cam_pos.lerp(boss_pos, (dt * 7.0).min(1.0));
    }

    // Масштабирование колесиком мыши
    let wheel = mouse_wheel().1;
    if wheel > 0.0 {
        *cam_zoom = (*cam_zoom * 1.15).min(2.0);
    } else if wheel < 0.0 {
        *cam_zoom = (*cam_zoom / 1.15).max(0.4);
    }

    // Ограничение камеры размерами карты
    cam_pos.x = cam_pos.x.clamp(200.0, MAP_WIDTH - 200.0);
    cam_pos.y = cam_pos.y.clamp(200.0, MAP_HEIGHT - 200.0);
}

fn draw_build_grid_overlay(cam_pos: Vec2, cam_zoom: f32, screen_w: f32, screen_h: f32) {
    const CELL: f32 = crate::content::structures::BUILD_GRID_SIZE;
    let half_w = screen_w / (2.0 * cam_zoom.max(0.15));
    let half_h = screen_h / (2.0 * cam_zoom.max(0.15));
    let min_x = (cam_pos.x - half_w).max(0.0);
    let max_x = (cam_pos.x + half_w).min(MAP_WIDTH);
    let min_y = (cam_pos.y - half_h).max(0.0);
    let max_y = (cam_pos.y + half_h).min(MAP_HEIGHT);
    let grid_color = Color::new(0.45, 0.72, 0.92, 0.18);

    let mut x = (min_x / CELL).floor() * CELL;
    while x <= max_x {
        draw_line(x, min_y, x, max_y, 0.7, grid_color);
        x += CELL;
    }
    let mut y = (min_y / CELL).floor() * CELL;
    while y <= max_y {
        draw_line(min_x, y, max_x, y, 0.7, grid_color);
        y += CELL;
    }
}

fn collect_boss_player_input(
    settings: &crate::render::main_menu::PlayerSettings,
    scene: &mut PlayScene,
    world_cam: &Camera2D,
) -> (Vec2, Vec2, bool) {
    use crate::render::main_menu::{BossControlScheme, PlayerControl};

    let dash_pressed = is_key_pressed(settings.key_for(PlayerControl::Dash));

    match settings.control_scheme {
        BossControlScheme::DirectKeyboard => {
            // Режим 1: только WASD и пробел
            if !scene.focus().waypoints.is_empty() {
                scene.focus_mut().waypoints.clear();
            }

            let mut move_dir = Vec2::ZERO;
            if is_key_down(settings.key_for(PlayerControl::Up)) {
                move_dir.y -= 1.0;
            }
            if is_key_down(settings.key_for(PlayerControl::Down)) {
                move_dir.y += 1.0;
            }
            if is_key_down(settings.key_for(PlayerControl::Left)) {
                move_dir.x -= 1.0;
            }
            if is_key_down(settings.key_for(PlayerControl::Right)) {
                move_dir.x += 1.0;
            }
            if move_dir.length_squared() > 1.0 {
                move_dir = move_dir.normalize();
            }

            let aim_dir = if move_dir.length_squared() > 0.01 {
                move_dir.normalize()
            } else {
                scene.focus().boss_facing
            };

            (move_dir, aim_dir, dash_pressed)
        }
        BossControlScheme::MouseRts => {
            // Режим 2: Движение на ПКМ, 'S' стоп, Shift — очередь приказов
            if is_key_pressed(settings.key_for(PlayerControl::Stop)) {
                scene.focus_mut().waypoints.clear();
            }

            let (mx, my) = mouse_position();
            let screen_w = screen_width();
            let screen_h = screen_height();

            let size = vec2(screen_w, screen_h);
            let mouse = vec2(mx, my);
            if is_mouse_button_pressed(MouseButton::Right)
                && !crate::render::ui::boss_hud_blocks_pointer(size, mouse, scene.focus().level_up_options.is_some())
            {
                let target_point = crate::render::ui::minimap_target(size, mouse)
                    .unwrap_or_else(|| world_cam.screen_to_world(mouse));

                let is_shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
                scene.queue_boss_waypoint(target_point, is_shift);
            }

            let mut move_dir = Vec2::ZERO;
            let max_speed = scene.focus().boss_inventory.get_movement_speed(160.0);
            let arrival_r = 22.0f32.max(max_speed * 0.08);

            while let Some(&target) = scene.focus().waypoints.front() {
                let to_target = target - scene.focus().boss_pos;
                let dist = to_target.length();
                if dist <= arrival_r {
                    scene.focus_mut().waypoints.pop_front();
                } else {
                    move_dir = to_target / dist;
                    break;
                }
            }

            let aim_dir = if move_dir.length_squared() > 0.01 {
                move_dir.normalize()
            } else {
                scene.focus().boss_facing
            };

            (move_dir, aim_dir, dash_pressed)
        }
    }
}

fn apply_player_profile(
    world: &mut World,
    settings: &crate::render::main_menu::PlayerSettings,
    role: crate::render::main_menu::GameRole,
) {
    world.bosses[0].boss_name = match role {
        crate::render::main_menu::GameRole::Director => "Соло-Босс".to_string(),
        crate::render::main_menu::GameRole::Boss => settings.nickname.chars().take(32).collect(),
    };
    world.bosses[0].boss_skin = settings.skin % 5;
    world.bosses[0].human_controlled = role == crate::render::main_menu::GameRole::Boss;
}

fn handle_player_input(world: &World, driver: &mut impl NetworkDriver, _world_cam: &Camera2D) {
    if let Some(director) = world.directors.first() {
        let is_shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let is_ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);

        // Переключение страницы мобов Директора: клавиши [1], [2], [3] и [Tab]
        if is_key_pressed(KeyCode::Tab) {
            let next_page = (director.mob_page + 1) % 3;
            driver.send_command(Command::SetMobPage { director_id: director.id, page: next_page });
        }
        if is_key_pressed(KeyCode::Key1) {
            driver.send_command(Command::SetMobPage { director_id: director.id, page: 0 });
        }
        if is_key_pressed(KeyCode::Key2) {
            driver.send_command(Command::SetMobPage { director_id: director.id, page: 1 });
        }
        if is_key_pressed(KeyCode::Key3) {
            driver.send_command(Command::SetMobPage { director_id: director.id, page: 2 });
        }

        if !is_ctrl {
            // 1. Горячие клавиши Q, W, E, R, A, S, D, F для спавна отрядов
            // (Shift = спавн на все деньги)
            let keys = [
                KeyCode::Q, KeyCode::W, KeyCode::E, KeyCode::R,
                KeyCode::A, KeyCode::S, KeyCode::D, KeyCode::F,
            ];
            for (i, key) in keys.iter().enumerate() {
                if is_key_pressed(*key) {
                    let tier = if director.mob_page == 2 {
                        if i == 0 { 17 } else if i == 1 { 18 } else { 0 }
                    } else {
                        (i + 1) as u8 + (director.mob_page * 8)
                    };
                    if tier > 0 {
                        if is_shift {
                            driver.send_command(Command::SpawnSquadMax { director_id: director.id, tier });
                        } else {
                            try_summon_squad(director, tier, driver);
                        }
                    }
                }
            }

            // 1.1 Горячие клавиши Z, X, C для улучшений Директора.
            if is_key_pressed(KeyCode::Z) {
                if is_shift {
                    driver.send_command(Command::UpgradeDirectorGradeMax { director_id: director.id, grade_type: 0 });
                } else {
                    driver.send_command(Command::UpgradeDirectorGrade { director_id: director.id, grade_type: 0 });
                }
            }
            if is_key_pressed(KeyCode::X) {
                if is_shift {
                    driver.send_command(Command::UpgradeDirectorGradeMax { director_id: director.id, grade_type: 1 });
                } else {
                    driver.send_command(Command::UpgradeDirectorGrade { director_id: director.id, grade_type: 1 });
                }
            }
            if is_key_pressed(KeyCode::C) {
                if is_shift {
                    driver.send_command(Command::UpgradeDirectorGradeMax { director_id: director.id, grade_type: 2 });
                } else {
                    driver.send_command(Command::UpgradeDirectorGrade { director_id: director.id, grade_type: 2 });
                }
            }
        }
    }
}

fn try_summon_squad(director: &crate::ecs::world::DirectorState, tier: u8, driver: &mut impl NetworkDriver) {
    let config = get_squad_config(tier);
    let is_unlocked = director.total_points_spent >= config.unlock_spent_threshold;

    // Кулдаун снят: при наличии очков душ призывать можно непрерывно!
    if is_unlocked && director.points >= config.cost {
        driver.send_command(Command::SpawnSquad {
            director_id: director.id,
            tier,
        });
    }
}

/// Advances one authoritative 20 Hz simulation tick for host/local runtime execution.
fn step_runtime_world_tick(
    world: &mut World,
    game_role: crate::render::main_menu::GameRole,
    director_model: &crate::ai::models::DirectorModel,
    input: BossInput,
) -> Option<tick::TickSummary> {
    let local_boss = game_role == crate::render::main_menu::GameRole::Boss;
    tick::step_match(
        world,
        local_boss.then_some(input),
        |world| {
            if local_boss {
                crate::ai::simulation::update_director_policy(world, world.game_time, director_model);
            }
        },
    )
}

fn advance_runtime_frame(
    world: &mut World,
    accumulator: &mut FrameTickAccumulator,
    elapsed_secs: f32,
    game_role: crate::render::main_menu::GameRole,
    director_model: &crate::ai::models::DirectorModel,
    input: &mut BossInput,
    mut before_tick: impl FnMut(&mut World),
    mut on_tick: impl FnMut(&mut World, tick::TickSummary),
) {
    for _ in 0..accumulator.advance_frame(elapsed_secs) {
        before_tick(world);
        let tick_input = BossInput { dash: std::mem::take(&mut input.dash), ..*input };
        let Some(summary) = step_runtime_world_tick(world, game_role, director_model, tick_input) else {
            accumulator.reset();
            break;
        };
        on_tick(world, summary);
        if tick::match_finished(world) {
            accumulator.reset();
            break;
        }
    }
}

/// Drain one batch in driver order. A running network host does this immediately
/// before each tick. Paused sessions still dispatch so they can resume.
/// At this boundary simulation_tick is the last completed tick. Pause and perk
/// changes apply here; held input and a latched dash are consumed by the next
/// successful tick. A remote dash reply acknowledges the latch, not motion.
fn apply_pending_frame_commands(
    world: &mut World,
    driver: &mut impl NetworkDriver,
    local_pause: &mut bool,
    batch: &mut Vec<Command>,
) {
    driver.poll_commands_into(batch);
    for command in batch.drain(..) {
        match command {
            Command::TogglePause { player_id, paused } => {
                apply_match_pause(world, player_id, paused);
                *local_pause = paused;
            }
            Command::RemoteAction { player_id, action_id, action } => {
                let accepted = apply_remote_action(world, player_id, action_id, action);
                if accepted && let PlayerAction::Pause { paused } = action {
                    *local_pause = paused;
                }
                driver.finish_remote_action(player_id, action_id, accepted);
            }
            _ => execute_command(world, command),
        }
    }
}

fn request_match_pause(
    scene: &mut PlayScene,
    driver: &mut impl NetworkDriver,
    local_pause: &mut bool,
    player_id: u8,
    paused: bool,
) {
    if driver.is_network_client() {
        if driver.is_network_connected() {
            driver.send_command(Command::TogglePause { player_id, paused });
        }
    } else if let PlayScene::Authority(world) = scene {
        apply_match_pause(world, player_id, paused);
        *local_pause = paused;
    }
}

fn apply_match_pause(world: &mut World, player_id: u8, paused: bool) {
    world.is_network_paused = paused;
    world.pause_initiator = paused.then(|| {
        if player_id == 0 {
            "Директор (Хост)".to_string()
        } else if player_id == world.bosses[0].id {
            format!("Босс ({})", world.bosses[0].boss_name)
        } else {
            format!("Босс #{}", player_id)
        }
    });
}

fn apply_remote_action(world: &mut World, player_id: PlayerId, action_id: u64, action: PlayerAction) -> bool {
    let accepted = !tick::match_finished(world) && world.run_authoritative(|world| match action {
        PlayerAction::Pause { paused } => {
            apply_match_pause(world, player_id, paused);
            true
        }
        PlayerAction::SelectPerk { choice_index, offer } => {
            crate::network::snapshot::perk_offer_stamp(world, player_id) == Some(offer)
                && crate::ecs::systems::coop::apply_player_perk_choice_by_index(world, player_id, choice_index)
        }
        PlayerAction::Dash => {
            if world.is_network_paused {
                return false;
            }
            if let Some(player) = world.boss_by_id_mut(player_id).filter(|boss| {
                boss.human_controlled && boss.boss_health.is_alive()
                    && boss.boss_dash_cooldown <= FIXED_SIM_DT && !boss.input_dash_pressed
                    && boss.accepted_remote_dash.is_none()
            }) {
                player.accepted_remote_dash = Some(tick::AcceptedRemoteDash {
                    action_id,
                    input: BossInput {
                        movement: player.input_move_dir,
                        aim: player.input_aim_dir,
                        dash: true,
                    },
                });
                true
            } else {
                false
            }
        }
    });
    if matches!(action, PlayerAction::Dash) {
        let event = if accepted { "accepted" } else { "rejected" };
        tick::log_remote_dash(event, player_id, action_id, world.simulation_tick);
    }
    accepted
}

fn execute_command(world: &mut World, cmd: Command) {
    world.run_authoritative(|world| execute_command_inner(world, cmd));
}

fn execute_command_inner(world: &mut World, cmd: Command) {
    match cmd {
        Command::SelectPerk { player_id, choice_index } => {
            crate::ecs::systems::coop::apply_player_perk_choice_by_index(world, player_id, choice_index);
        }
        Command::SpawnSquad { director_id, tier } => {
            if !(1..=18).contains(&tier) {
                return;
            }
            let config = get_squad_config(tier);
            let is_hero = tier >= 17;
            let can_hero_spawn = if is_hero {
                let any_obelisk_active = world.structures.iter().any(|s| {
                    s.structure_type == crate::content::structures::STRUCTURE_OBELISK && s.is_active
                });
                let hero_alive = world.mobs.iter().any(|m| m.is_hero && m.health.is_alive());
                let cooldown_ready = world.directors.iter().find(|d| d.id == director_id).map_or(false, |d| d.hero_cooldown <= 0.0);
                !any_obelisk_active && !hero_alive && cooldown_ready
            } else {
                true
            };
            let can_spawn = can_hero_spawn && if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                director.spend_points(config.cost)
            } else {
                false
            };
            if can_spawn {
                spawn_squad_perimeter(world, tier);
                if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                    director.time_since_last_spawn = 0.0;
                    if is_hero {
                        director.hero_cooldown = director.hero_max_cooldown;
                    }
                }
                world.push_audio(crate::audio::AudioEvent::SummonMob);
            }
        }
        Command::SpawnSquadMax { director_id, tier } => {
            if !(1..=18).contains(&tier) {
                return;
            }
            if tier >= 17 {
                execute_command_inner(world, Command::SpawnSquad { director_id, tier });
                return;
            }
            let config = get_squad_config(tier);
            let mut count = 0;
            if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                let is_unlocked = director.total_points_spent >= config.unlock_spent_threshold;
                if is_unlocked {
                    while director.spend_points(config.cost) && count < 50 {
                        count += 1;
                    }
                }
            }
            for _ in 0..count {
                spawn_squad_perimeter(world, tier);
            }
            if count > 0 {
                if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                    director.time_since_last_spawn = 0.0;
                }
                world.push_audio(crate::audio::AudioEvent::SummonMob);
                world.add_floating_text(
                    world.bosses[0].boss_pos,
                    format!("ПРИЗЫВ НА ВСЕ: +{} отрядов {}!", count, config.name),
                    GOLD,
                    1.5,
                );
            }
        }
        Command::UpgradeDirectorGrade { director_id, grade_type } => {
            let mut notification = None;
            let mut carapace_upgraded = false;
            if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                match grade_type {
                    0 => {
                        if director.grade_fury < crate::ecs::world::MAX_DIRECTOR_GRADE {
                            let cost = 100.0 * (director.grade_fury as f32 + 1.0);
                            if director.spend_points(cost) {
                                director.grade_fury += 1;
                                notification = Some((format!("ЯРОСТЬ КРОВИ (Ур. {})", director.grade_fury), RED));
                            }
                        }
                    }
                    1 => {
                        if director.grade_carapace < crate::ecs::world::MAX_DIRECTOR_GRADE {
                            let cost = 120.0 * (director.grade_carapace as f32 + 1.0);
                            if director.spend_points(cost) {
                                director.grade_carapace += 1;
                                carapace_upgraded = true;
                                notification = Some((format!("ПАНЦИРЬ (Ур. {})", director.grade_carapace), SKYBLUE));
                            }
                        }
                    }
                    2 => {
                        if director.grade_pestilence < crate::ecs::world::MAX_DIRECTOR_GRADE {
                            let cost = 150.0 * (director.grade_pestilence as f32 + 1.0);
                            if director.spend_points(cost) {
                                director.grade_pestilence += 1;
                                notification = Some((format!("ЧУМНЫЕ СПОРЫ (Ур. {})", director.grade_pestilence), LIME));
                            }
                        }
                    }
                    _ => {}
                }
            }
            if carapace_upgraded {
                crate::content::structures::upgrade_structure_carapace(world, 1);
            }
            if let Some((text, col)) = notification {
                world.add_floating_text(world.bosses[0].boss_pos, text, col, 1.4);
                world.push_audio(crate::audio::AudioEvent::UpgradeGrade);
            }
        }
        Command::UpgradeDirectorGradeMax { director_id, grade_type } => {
            let mut notification = None;
            let mut carapace_upgrades = 0u32;
            if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                let mut upgraded = 0;
                match grade_type {
                    0 => {
                        while upgraded < 1000 && director.grade_fury < crate::ecs::world::MAX_DIRECTOR_GRADE {
                            let cost = 100.0 * (director.grade_fury as f32 + 1.0);
                            if director.spend_points(cost) {
                                director.grade_fury += 1;
                                upgraded += 1;
                            } else {
                                break;
                            }
                        }
                        if upgraded > 0 {
                            notification = Some((format!("ЯРОСТЬ КРОВИ (+{} ур. -> Ур. {})", upgraded, director.grade_fury), RED));
                        }
                    }
                    1 => {
                        while upgraded < 1000 && director.grade_carapace < crate::ecs::world::MAX_DIRECTOR_GRADE {
                            let cost = 120.0 * (director.grade_carapace as f32 + 1.0);
                            if director.spend_points(cost) {
                                director.grade_carapace += 1;
                                upgraded += 1;
                            } else {
                                break;
                            }
                        }
                        carapace_upgrades = upgraded;
                        if upgraded > 0 {
                            notification = Some((format!("ПАНЦИРЬ (+{} ур. -> Ур. {})", upgraded, director.grade_carapace), SKYBLUE));
                        }
                    }
                    2 => {
                        while upgraded < 1000 && director.grade_pestilence < crate::ecs::world::MAX_DIRECTOR_GRADE {
                            let cost = 150.0 * (director.grade_pestilence as f32 + 1.0);
                            if director.spend_points(cost) {
                                director.grade_pestilence += 1;
                                upgraded += 1;
                            } else {
                                break;
                            }
                        }
                        if upgraded > 0 {
                            notification = Some((format!("ЧУМНЫЕ СПОРЫ (+{} ур. -> Ур. {})", upgraded, director.grade_pestilence), LIME));
                        }
                    }
                    _ => {}
                }
            }
            crate::content::structures::upgrade_structure_carapace(world, carapace_upgrades);
            if let Some((text, col)) = notification {
                world.add_floating_text(world.bosses[0].boss_pos, text, col, 1.5);
                world.push_audio(crate::audio::AudioEvent::UpgradeGrade);
            }
        }
        Command::PlaceStructure {
            director_id,
            structure_type,
            pos,
        } => {
            let pos = Vec2::from(pos);
            if !crate::core::is_map_position(pos) {
                return;
            }
            match structure_type {
                STRUCTURE_WALL => {
                    let clamped_pos = snap_to_build_grid(pos);
                    let mut can_build = false;
                    if can_place_wall(world, clamped_pos) {
                        if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                            if director.wall_cooldown <= 0.0 && director.spend_points(WALL_COST) {
                                director.wall_cooldown = director.wall_max_cooldown;
                                can_build = true;
                            }
                        }
                    }
                    if can_build {
                        try_spawn_wall(world, clamped_pos);
                        world.push_audio(crate::audio::AudioEvent::AltarBuild);
                    }
                }
                altar_type if altar_tier_from_structure_type(altar_type).is_some() => {
                    let tier = altar_tier_from_structure_type(altar_type).unwrap_or(1);
                    let cost = altar_cost(tier);
                    let cooldown = altar_cooldown(tier);
                    let clamped_pos = snap_altar_to_grid(pos);
                    let mut can_build = false;
                    if can_place_blood_altar(world, clamped_pos) {
                        if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                            if director.altar_cooldown_for_tier(tier) <= 0.0
                                && director.spend_points(cost)
                            {
                                director.set_altar_cooldown_for_tier(tier, cooldown);
                                can_build = true;
                            }
                        }
                    }
                    if can_build {
                        try_spawn_tier_altar(world, clamped_pos, tier);
                        world.push_audio(crate::audio::AudioEvent::AltarBuild);
                    }
                }
                _ => {}
            }
        }
        Command::JoinBoss { player_id, name, skin, ready } => {
            if !valid_boss_id(player_id) {
                return;
            }
            if player_id != PRIMARY_BOSS_ID && world.boss_by_id(player_id).is_none() {
                let angle = (player_id - 2) as f32 * std::f32::consts::TAU / (MAX_BOSSES - 1) as f32;
                let spawn_pos = Vec2::new(MAP_WIDTH * 0.5, MAP_HEIGHT * 0.5)
                    + Vec2::new(angle.cos(), angle.sin()) * 150.0;
                world.add_coop_boss(player_id, spawn_pos, &name, skin);
            }
            if let Some(player) = world.boss_by_id_mut(player_id) {
                player.human_controlled = ready;
                player.boss_name = name.chars().take(32).collect();
                player.boss_skin = skin % 5;
                player.input_move_dir = Vec2::ZERO;
                player.input_dash_pressed = false;
            }
        }
        Command::BossInput { player_id, move_dir, aim_dir, dash_pressed } => {
            if !move_dir.is_finite() || !aim_dir.is_finite() {
                return;
            }
            let input = BossInput { movement: move_dir.into(), aim: aim_dir.into(), dash: dash_pressed };
            if let Some(player) = world.boss_by_id_mut(player_id) {
                let input = input.sanitized(player.boss_facing);
                player.input_move_dir = input.movement;
                player.input_aim_dir = input.aim;
                player.input_dash_pressed |= input.dash;
            }
        }
        Command::DisconnectBoss { player_id } => {
            if let Some(player) = world.boss_by_id_mut(player_id) {
                player.human_controlled = false;
                player.input_move_dir = Vec2::ZERO;
                player.input_dash_pressed = false;
            }
        }
        Command::SetMobPage { director_id, page } if page <= 2 => {
            if let Some(director) = world.directors.iter_mut().find(|d| d.id == director_id) {
                director.mob_page = page;
            }
        }
        _ => {}
    }
}

fn draw_game_over(scene: &PlayScene, clock: &GameClock, victory: bool, fonts: &GameFonts) {
    let screen_w = screen_width();
    let screen_h = screen_height();

    // Затемнение фона
    draw_rectangle(0.0, 0.0, screen_w, screen_h, Color::new(0.0, 0.0, 0.0, 0.85));

    let title = if victory {
        "ПОБЕДА ДИРЕКТОРА ЗЛА! БОСС УНИЧТОЖЕН!"
    } else {
        "ПОРАЖЕНИЕ! БОСС ВЫЖИЛ!"
    };
    let title_color = if victory { GREEN } else { RED };
    let title_font_size = 44.0;
    let tw = fonts.measure_text(title, title_font_size).width;
    fonts.draw_text(title, (screen_w - tw) / 2.0, screen_h * 0.25, title_font_size, title_color);

    // Статистика сражения
    let world = scene.view();
    let damage = match scene {
        PlayScene::Authority(world) => format!("{:.0}", world.total_damage_dealt_to_boss),
        PlayScene::Guest(_) => "—".to_owned(),
    };
    let director = world.directors.first();
    let total_spawned = director.map(|d| d.total_mobs_spawned).unwrap_or(0);
    let total_spent = director.map(|d| d.total_points_spent).unwrap_or(0.0);
    let final_income = director.map(|d| d.income_rate).unwrap_or(0.0);

    let stats = [
        format!("Время выживания босса: {}", clock.formatted_elapsed()),
        format!("Финальный уровень босса: {}", world.bosses[0].boss_inventory.level),
        format!("Суммарный нанесенный урон: {damage}"),
        format!("Призвано монстров: {}", total_spawned),
        format!("Потрачено очков душ: {:.0}", total_spent),
        format!("Финальный доход: +{:.1} каждые 2 сек", final_income),
    ];

    let start_y = screen_h * 0.36;
    for (i, stat) in stats.iter().enumerate() {
        let sw = fonts.measure_text(stat, 20.0).width;
        fonts.draw_text(stat, (screen_w - sw) / 2.0, start_y + (i as f32) * 34.0, 20.0, WHITE);
    }

    // Подсказка перезапуска
    let restart_prompt = "Нажмите [ Пробел ] для перезапуска сражения | [ Esc ] в меню";
    let rw = fonts.measure_text(restart_prompt, 22.0).width;
    fonts.draw_text(restart_prompt, (screen_w - rw) / 2.0, screen_h * 0.78, 22.0, GOLD);
}

fn export_frames_cli(duration: f32, out_path: &str) {
    use std::io::Write;
    use flate2::write::GzEncoder;
    use flate2::Compression;

    println!("============================================================");
    println!(" [SPATIAL DATASET EXPORTER] Starting Headless Simulation...");
    let rules = MatchRules::with_cap_seconds(duration);
    println!(" Target match duration per seed: {:.2}s", rules.cap_seconds());

    let (boss_model, director_model) = crate::ai::load_trained_models();
    let boss_model = boss_model.unwrap_or_default();
    let director_model = director_model.unwrap_or_default();

    let seeds = [42u64, 1337u64, 2026u64, 777u64, 9999u64];
    let mut all_frames: Vec<Vec<[usize; 2]>> = Vec::new();
    let mut total_coords = 0usize;
    let mut min_cells_in_frame = usize::MAX;
    let mut max_cells_in_frame = 0usize;

    for (i, &seed) in seeds.iter().enumerate() {
        println!(" -> Running match {}/{} (seed: {})...", i + 1, seeds.len(), seed);
        let (result, frames) = crate::ai::simulation::run_headless_simulation_collecting_frames(
            &boss_model,
            &director_model,
            seed,
            rules,
            1,
        );
        println!(
            "    Survived: {:.1}s, Boss Won: {}, Altars: {}, Mobs spawned: {}",
            result.survival_time,
            result.boss_won,
            result.altars_built,
            result.mobs_spawned_by_tier.iter().sum::<usize>()
        );
        for frame in &frames {
            let len = frame.len();
            total_coords += len;
            min_cells_in_frame = min_cells_in_frame.min(len);
            max_cells_in_frame = max_cells_in_frame.max(len);
        }
        all_frames.extend(frames);
    }

    if all_frames.is_empty() {
        eprintln!("Error: No frames collected!");
        return;
    }

    let avg_cells = total_coords as f64 / all_frames.len() as f64;
    println!("------------------------------------------------------------");
    println!(" Total frames recorded: {}", all_frames.len());
    println!(" Total active cell occurrences: {}", total_coords);
    println!(" Cells per frame: min={}, max={}, avg={:.1}", min_cells_in_frame, max_cells_in_frame, avg_cells);

    // Ensure output parent directory exists
    if let Some(parent) = std::path::Path::new(out_path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let json_bytes = serde_json::to_vec(&all_frames).expect("Failed to serialize frames to JSON");
    std::fs::write(out_path, &json_bytes).expect("Failed to write JSON file");
    println!(" Saved raw JSON: {} ({:.2} MB)", out_path, json_bytes.len() as f64 / (1024.0 * 1024.0));

    // Also write .gz compressed version
    let gz_path = format!("{}.gz", out_path);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&json_bytes).expect("Failed to compress JSON");
    let gz_bytes = encoder.finish().expect("Failed to finish gzip");
    std::fs::write(&gz_path, &gz_bytes).expect("Failed to write GZ file");
    println!(" Saved compressed GZ: {} ({:.2} KB)", gz_path, gz_bytes.len() as f64 / 1024.0);
    println!("============================================================");
}

#[cfg(test)]
mod runtime_tick_tests {
    use super::*;

    #[test]
    fn authority_rejects_invalid_commands_and_normalizes_large_finite_directions() {
        let mut world = World::seeded(7, true);
        let director_id = world.directors[0].id;
        world.directors[0].points = 1_000.0;
        for pos in [vec2(f32::NAN, 50.0), vec2(50.0, f32::INFINITY), vec2(-1.0, 1.0), vec2(MAP_WIDTH + 1.0, 1.0)] {
            for structure_type in [STRUCTURE_WALL, structure_type_for_altar_tier(1)] {
                execute_command(&mut world, Command::PlaceStructure { director_id, structure_type, pos: pos.into() });
            }
        }
        execute_command(&mut world, Command::SpawnSquad { director_id, tier: 0 });
        execute_command(&mut world, Command::SpawnSquadMax { director_id, tier: 255 });
        execute_command(&mut world, Command::JoinBoss { player_id: 9, name: "extra".into(), skin: 0, ready: true });
        execute_command(&mut world, Command::SetMobPage { director_id, page: 255 });
        assert!(world.structures.is_empty() && world.mobs.is_empty() && world.bosses.others().is_empty());
        assert_eq!(world.directors[0].points, 1_000.0);
        assert_eq!(world.directors[0].mob_page, 0);

        execute_command(&mut world, Command::BossInput {
            player_id: 1, move_dir: vec2(f32::MAX, f32::MAX).into(),
            aim_dir: vec2(-f32::MAX, f32::MAX).into(), dash_pressed: false,
        });
        let movement = world.bosses[0].input_move_dir;
        let aim = world.bosses[0].input_aim_dir;
        assert!(movement.is_finite() && (movement.length() - 1.0).abs() < 1e-6 && movement.x > 0.0);
        assert!(aim.is_finite() && (aim.length() - 1.0).abs() < 1e-6 && aim.x < 0.0);
        execute_command(&mut world, Command::BossInput {
            player_id: 1, move_dir: vec2(f32::NAN, 0.0).into(), aim_dir: Vec2::X.into(), dash_pressed: true,
        });
        assert_eq!(world.bosses[0].input_move_dir, movement);
        assert_eq!(world.bosses[0].input_aim_dir, aim);
        assert!(!world.bosses[0].input_dash_pressed);

        world.queue_boss_waypoint(vec2(-10.0, 200.0), false);
        world.queue_boss_waypoint(vec2(100.0, f32::NAN), false);
        assert_eq!(world.bosses[0].waypoints.len(), 1);
        assert_eq!(world.bosses[0].waypoints.front().copied(), Some(vec2(35.0, 200.0)));
        assert!(world.visual_effects().move_click_effects.is_empty());

        execute_command(&mut world, Command::PlaceStructure { director_id, structure_type: STRUCTURE_WALL, pos: Vec2::ZERO.into() });
        assert_eq!(world.structures.len(), 1, "the arena boundary is a valid placement input");
    }

    #[test]
    fn pending_commands_apply_before_ticks_even_while_paused() {
        let mut world = World::seeded(202, true);
        world.bosses[0].human_controlled = true;
        let mut driver = UdpDriver::local();
        let mut paused = false;
        let mut batch = Vec::new();
        driver.send_command(Command::TogglePause { player_id: 0, paused: true });
        driver.send_command(Command::BossInput {
            player_id: 1,
            move_dir: Vec2::X.into(),
            aim_dir: Vec2::X.into(),
            dash_pressed: true,
        });
        apply_pending_frame_commands(&mut world, &mut driver, &mut paused, &mut batch);
        assert!(paused && world.is_network_paused);
        assert!(world.bosses[0].input_dash_pressed);
        assert!(tick::step_match(&mut world, None, |_| {}).is_none());
        assert_eq!(world.simulation_tick, 0);

        driver.send_command(Command::TogglePause { player_id: 0, paused: false });
        apply_pending_frame_commands(&mut world, &mut driver, &mut paused, &mut batch);
        assert!(!paused && !world.is_network_paused);
        assert_eq!(world.simulation_tick, 0);
        assert!(driver.poll_commands().is_empty());
        assert_eq!(tick::step_match(&mut world, None, |_| {}).unwrap().dashes, 1);
        assert_eq!(tick::step_match(&mut world, None, |_| {}).unwrap().dashes, 0);
    }

    #[test]
    fn runtime_and_headless_replay_the_same_inputs_per_tick() {
        fn replay(headless: bool) -> Vec<Vec<u32>> {
            use crate::ecs::world::MobEntity;
            use crate::protocol::commands::NetVec2;

            crate::core::rand::seed(202);
            let mut world = World::new();
            world.is_headless = headless;
            world.bosses[0].human_controlled = true;
            world.bosses[0].boss_pos = Vec2::new(1000.0, 1000.0);
            let boss_pos = world.bosses[0].boss_pos;
            world.mobs.push(MobEntity::new_test(100, boss_pos + Vec2::new(225.0, 0.0), 1));
            world.next_entity_id = 101;
            world.rebuild_spatial_grid();
            let model = crate::ai::models::DirectorModel::default();
            let mut states = Vec::new();
            for index in 0..80 {
                let movement = if index < 20 { Vec2::X } else { Vec2::ZERO };
                let input = BossInput { movement, aim: Vec2::X, dash: index == 10 };
                if headless {
                    tick::step_match(&mut world, Some(input), |_| {});
                } else {
                    execute_command(&mut world, Command::BossInput {
                        player_id: 1,
                        move_dir: NetVec2::from(movement),
                        aim_dir: NetVec2::from(Vec2::X),
                        dash_pressed: input.dash,
                    });
                    step_runtime_world_tick(
                        &mut world, crate::render::main_menu::GameRole::Director, &model, input,
                    ).unwrap();
                }
                let mut state = vec![
                    world.simulation_tick,
                    world.game_time.to_bits(),
                    world.bosses[0].boss_pos.x.to_bits(),
                    world.bosses[0].boss_pos.y.to_bits(),
                    world.bosses[0].boss_health.current.to_bits(),
                    world.bosses[0].boss_dash_cooldown.to_bits(),
                    world.bosses[0].boss_inventory.current_xp.to_bits(),
                    world.gems.len() as u32,
                ];
                for mob in &world.mobs {
                    state.extend([mob.id as u32, mob.health.current.to_bits(), mob.pos.x.to_bits(), mob.pos.y.to_bits()]);
                }
                for projectile in &world.projectiles {
                    state.extend([projectile.id as u32, projectile.pos.x.to_bits(), projectile.pos.y.to_bits()]);
                }
                states.push(state);
            }
            states
        }

        assert_eq!(replay(false), replay(true));
    }

    #[test]
    fn test_runtime_world_tick_single_decrement_coop_timers_and_dash() {
        let mut world = World::new();
        world.is_headless = true;
        world.bosses[0].boss_pos = Vec2::new(2000.0, 2000.0);
        world.bosses[0].boss_dash_cooldown = 0.0;
        world.add_coop_boss(2, Vec2::new(2500.0, 2000.0), "Bot2".to_string(), 0);
        world.bosses[1].boss_dash_cooldown = 1.0;
        world.bosses[1].boss_invulnerable_timer = 0.25;

        let director_model = crate::ai::models::DirectorModel::default();
        step_runtime_world_tick(
            &mut world,
            crate::render::main_menu::GameRole::Boss,
            &director_model,
            BossInput { movement: Vec2::X, aim: Vec2::X, dash: true },
        ).unwrap();

        assert_eq!(world.simulation_tick, 1);
        assert!(
            world.bosses[0].boss_dash_cooldown > 0.0 && world.bosses[0].boss_invulnerable_timer > 0.0,
            "Player dash must activate inside 20Hz runtime tick"
        );
        assert!(
            (world.bosses[1].boss_dash_cooldown - 0.95).abs() < 1e-4,
            "Runtime 20Hz tick must decrement AI co-op dash cooldown once by 0.05s, got {}",
            world.bosses[1].boss_dash_cooldown
        );
        assert!(
            (world.bosses[1].boss_invulnerable_timer - 0.20).abs() < 1e-4,
            "Runtime 20Hz tick must decrement AI co-op invuln once by 0.05s, got {}",
            world.bosses[1].boss_invulnerable_timer
        );
    }
}
