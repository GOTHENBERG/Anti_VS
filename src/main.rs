#![allow(dead_code)]

use macroquad::prelude::*;

use anti_vs_sim::{ai, content, core, ecs, protocol};
use anti_vs_sim::authority::{
    apply_match_pause, apply_remote_action_with_presentation, execute_command_with_presentation,
};
#[cfg(test)]
use anti_vs_sim::authority::{apply_remote_action, execute_command};
use anti_vs_sim::presentation::PresentationSink;
#[cfg(test)]
use anti_vs_sim::presentation::NoPresentation;
#[cfg(feature = "allocation-profile")]
use anti_vs_sim::allocation_profile;
mod audio;
mod bench;
mod balance_audit;
mod network;
mod camera_input;
mod play_scene;
use play_scene::PlayScene;
mod replay;
mod render;
mod window_presentation;

use crate::audio::AudioManager;

use crate::content::mobs::{get_squad_config, spawn_squad_perimeter};
use crate::content::structures::{
    can_place_blood_altar, can_place_wall, spawn_blood_altar_with_presentation, spawn_corner_obelisks,
    snap_to_build_grid, snap_altar_to_grid,
    altar_cost, structure_type_for_altar_tier,
    WALL_COST,
    STRUCTURE_WALL,
};
use crate::core::time::{FrameTickAccumulator, GameClock, MatchRules};
use crate::ecs::systems::tick::{self, BossInput};

#[derive(PartialEq, Clone, Copy, Debug)]
enum PlacementMode {
    None,
    Altar,
    Wall,
}
use crate::core::{MAP_HEIGHT, MAP_WIDTH};
use crate::ecs::world::World;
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

#[cfg(all(feature = "qa-panel", feature = "iroh-net"))]
compile_error!("Build the standalone QA room with --no-default-features --features qa-panel.");

#[cfg(feature = "qa-panel")]
mod qa;

#[cfg(feature = "qa-panel")]
fn main() {
    qa::start();
}

#[cfg(not(feature = "qa-panel"))]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().skip(1).any(|a| a == "--qa" || a.starts_with("--qa=")) {
        eprintln!("Standalone QA binary required.");
        std::process::exit(2);
    }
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
    if anti_vs_sim::cli::dispatch(&args) {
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
    use crate::render::main_menu::{Hotkey, MOB_SLOTS};
    if args.len() == 2 && args[1] == "--art-review" {
        let textures = GameTextures::load().await;
        crate::render::art_review::export(&GameFonts::load(), &textures).await;
        return;
    }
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
    let mut hud_epoch = None;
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
    // Explicit test automation export. Never include the room capability in logs.
    if let Some(index) = args.iter().position(|arg| arg == "--export-invitation") {
        let path = args.get(index + 1).filter(|arg| !arg.starts_with("--"));
        let result = match (path, net_driver.invitation_code()) {
            (Some(path), Some(code)) => std::fs::write(path, code),
            _ => Err(std::io::Error::other("requires an iroh host and a file path")),
        };
        if let Err(error) = result {
            eprintln!("Invitation export failed: {error}");
            return;
        }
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
    let mut textures = GameTextures::load_with_pack(menu.settings.mob_pack).await;
    if args.iter().any(|a| a == "--profile-live") {
        bench::run_live_frame_profile(&fonts, &textures).await;
        return;
    }
    let mut audio = AudioManager::load().await;
    menu.apply_mix(&mut audio);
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
        menu.draw(&fonts, &mut textures);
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
    let mut pause_menu = crate::render::settings::PauseMenu::default();
    if args.iter().any(|arg| arg == "--settings") {
        pause_menu.open_settings(&mut menu);
    }
    let mut pause_menu_was_open = false;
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

    let mut camera_drag = camera_input::CameraDrag::default();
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
    let mut boss_walks = render::sprites::WalkCycles::default();

    // Запуск динамичного джазового / симфонического плейлиста (со случайного трека)
    if !auto_screenshot && !auto_codex && !auto_dossier && !auto_recipe && !auto_settings {
        audio.shuffle_start();
    }

    loop {
        let elapsed_frame_secs = get_frame_time();
        let frame_dt = elapsed_frame_secs.min(0.25);
        frame_count += 1;
        let pointer = camera_input::PointerFrame::poll();

        let pause_open = !show_main_menu && (is_paused || scene.paused());
        if pause_menu_was_open && !pause_open {
            pause_menu = crate::render::settings::PauseMenu::default();
            menu.reset_preferences_view();
        }
        pause_menu_was_open = pause_open;
        let pause_captures_keys = pause_open && pause_menu.captures_escape();

        if !show_main_menu
            && !pause_captures_keys
            && game_role == crate::render::main_menu::GameRole::Director
            && menu.settings.down(Hotkey::AltarMode)
        {
            let page_offset = if let Some(director) = scene.view().directors.first() {
                director.mob_page * 8
            } else {
                0
            };
            if let Some(tier) = MOB_SLOTS.into_iter().enumerate().find_map(|(slot, action)| {
                let tier = 1 + slot as u8 + page_offset;
                (tier <= crate::content::structures::MAX_ALTAR_TIER && menu.settings.pressed(action)).then_some(tier)
            }) {
                selected_altar_tier = tier;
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
            if let Some(action) = menu.draw_with_audio(&fonts, &mut textures, &mut audio) {
                let launch: Result<_, String> = match action {
                    crate::render::main_menu::MenuAction::Quit => break,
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
                        boss_walks = render::sprites::WalkCycles::default();
                        crate::render::ui::reset_health(&mut boss_hud, &mut director_hud);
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
            camera_drag.cancel();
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
                    camera_drag.cancel();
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
                camera_drag.cancel();
                next_frame().await;
                continue;
            }
        }

        if std::env::args().any(|a| a == "--boss-levelup") && frame_count == 10 && let PlayScene::Authority(world, _) = &mut scene {
            world.bosses.pending_level_ups[0] = 1;
            world.bosses.perk_offer_id[0] = world.bosses.perk_offer_id[0].wrapping_add(1);
            world.bosses.level_up_options[0] = Some(crate::ecs::systems::boss_ai::generate_perk_choices(&world.bosses.boss_inventory[0]));
        }

        if auto_screenshot && frame_count == 10 && let PlayScene::Authority(world, _) = &mut scene {
            world.bosses.boss_inventory[0].weapons.push(crate::ecs::components::inventory::WeaponSlot {
                kind: crate::ecs::components::inventory::WeaponType::NetherBlaze,
                level: 8,
                cooldown_timer: 0.0,
                base_cooldown: 0.5,
                damage: 48.0,
                is_evolved: true,
                limit_break_level: 0,
                bonus_projectiles: 0,
            });
            world.bosses.boss_inventory[0].weapons.push(crate::ecs::components::inventory::WeaponSlot {
                kind: crate::ecs::components::inventory::WeaponType::HolyHammer,
                level: 3,
                cooldown_timer: 0.0,
                base_cooldown: 1.2,
                damage: 35.0,
                is_evolved: false,
                limit_break_level: 0,
                bonus_projectiles: 0,
            });
            world.bosses.boss_inventory[0].weapons.push(crate::ecs::components::inventory::WeaponSlot {
                kind: crate::ecs::components::inventory::WeaponType::ThunderOrb,
                level: 2,
                cooldown_timer: 0.0,
                base_cooldown: 1.0,
                damage: 25.0,
                is_evolved: false,
                limit_break_level: 0,
                bonus_projectiles: 0,
            });
            world.bosses.boss_inventory[0].passives.push(crate::ecs::components::inventory::PassiveSlot {
                kind: crate::ecs::components::inventory::PassiveType::GiantHeart,
                level: 3,
            });
            world.bosses.boss_inventory[0].passives.push(crate::ecs::components::inventory::PassiveSlot {
                kind: crate::ecs::components::inventory::PassiveType::LightArmor,
                level: 2,
            });
            world.bosses.boss_inventory[0].passives.push(crate::ecs::components::inventory::PassiveSlot {
                kind: crate::ecs::components::inventory::PassiveType::CrimsonHeartstone,
                level: 1,
            });
            world.bosses.boss_inventory[0].passives.push(crate::ecs::components::inventory::PassiveSlot {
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
        if !pause_captures_keys && menu.settings.pressed(Hotkey::Mute) {
            audio.toggle_mute();
        }

        let my_player_id = net_driver.assigned_player_id().unwrap_or(if game_role == crate::render::main_menu::GameRole::Director { 0 } else { 1 });

        // Инфернальный кодекс по I
        if !pause_captures_keys && menu.settings.pressed(Hotkey::Codex) {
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
        if !pause_captures_keys && is_key_pressed(KeyCode::Escape) {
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
        if !pause_captures_keys && menu.settings.pressed(Hotkey::Screenshot) {
            get_screen_data().export_png("screenshot.png");
        }

        // Проверка окончания матча
        let boss_team_alive = scene.view().bosses.iter().any(|b| b.boss_health.is_alive());
        let remote_outcome = net_driver.lock().authoritative_match_outcome();
        let is_game_over = match &scene {
            PlayScene::Authority(world, _) => tick::match_finished(world),
            PlayScene::Guest(_) => remote_outcome.is_some(),
        };
        if !boss_team_alive && !boss_death_sound_played {
            audio.handle_event(crate::audio::AudioEvent::BossDeath);
            boss_death_sound_played = true;
        }

        // Управление плейлистом: N — след. трек, P — пред. трек
        if !pause_captures_keys && menu.settings.pressed(Hotkey::TrackNext) {
            audio.next_track();
            audio.handle_event(crate::audio::AudioEvent::UiClick);
        }
        if !pause_captures_keys && menu.settings.pressed(Hotkey::TrackPrev) {
            audio.prev_track();
            audio.handle_event(crate::audio::AudioEvent::UiClick);
        }

        // Быстрое переключение режима управления Боссом: [F2]
        if !pause_captures_keys && menu.settings.pressed(Hotkey::ControlMode) {
            menu.toggle_control_scheme();
            let mode_name = menu.settings.boss_controls_hint();
            scene.add_floating_text(scene.focus().boss_pos, mode_name, GOLD, 1.4);
            audio.handle_event(crate::audio::AudioEvent::UiClick);
        }

        // 1. Управление камерой на большой карте: Стрелки + колесо мыши + центрирование по Пробелу (Space)
        if !pause_captures_keys {
            handle_camera_input(
                &menu.settings,
                &mut cam_pos,
                &mut cam_zoom,
                &mut follow_boss,
                scene.focus().boss_pos,
                frame_dt,
            );
        }

        let screen_w = screen_width();
        let screen_h = screen_height();
        let mut world_cam = scene.camera(cam_pos, cam_zoom, vec2(screen_w, screen_h), follow_boss);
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
        // If the authority resumes during this frame, the keys sampled while
        // the overlay was open still belong to the overlay.
        let allow_play_input = is_running && !pause_open;
        if allow_play_input {
            match game_role {
                crate::render::main_menu::GameRole::Director => {
                    if let PlayScene::Authority(world, _) = &scene { handle_player_input(world, &mut *net_driver.lock(), &menu.settings); }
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
        if !allow_play_input && net_driver.is_network_client() && game_role == crate::render::main_menu::GameRole::Boss {
            if let Some(player_id) = net_driver.assigned_player_id() {
                net_driver.send_command(Command::BossInput {
                    player_id,
                    move_dir: Vec2::ZERO.into(),
                    aim_dir: scene.focus().boss_facing.into(),
                    dash_pressed: false,
                });
            }
        }

        if let PlayScene::Authority(world, presentation) = &mut scene
            && (!net_driver.is_networked() || !is_running) {
            apply_pending_frame_commands_with_presentation(presentation, world, &mut *net_driver.lock(), &mut is_paused, &mut frame_commands);
        }

        // A pause from this batch stops the frame immediately. If the frame
        // started paused (is_running == false), unpause can advance only next frame.
        if let PlayScene::Authority(world, presentation) = &mut scene && is_running && !is_paused && !world.is_network_paused {
            let mut input = BossInput { movement: player_move_dir, aim: player_aim_dir, dash: latched_boss_dash };
            let before_audio = audio::HitStamp::primary(world.bosses.row(0));
            advance_runtime_frame_with_presentation(presentation, world, &mut sim_accumulator, elapsed_frame_secs, game_role, &director_model, &mut input, |world, presentation| {
                if net_driver.is_networked() {
                    apply_pending_frame_commands_with_presentation(presentation, world, &mut *net_driver.lock(), &mut is_paused, &mut frame_commands);
                }
                boss_walks.before_tick(&world.bosses);
            }, |world, presentation, _| {
                clock.sync(world);
                audio.process_events(presentation.drain_audio_events());
            });
            // Only confirmed, non-lethal contact/projectile hits in the authority frame.
            if audio::HitStamp::primary(world.bosses.row(0)).struck_since(before_audio) {
                audio.handle_event(audio::AudioEvent::BossHit);
            }
            latched_boss_dash = input.dash;
        } else {
            sim_accumulator.reset();
            latched_boss_dash = false;
        }
        audio.update_music(frame_dt, cam_pos, scene.focus().boss_pos);
        if net_driver.is_networked() && let PlayScene::Authority(world, _) = &scene {
            net_driver.lock().publish_snapshot(&world.replication_frame());
        }

        // 5. Отрисовка мира через камеру с Viewport Frustum Culling
        // Do not let speculative movement influence RTS waypoint completion,
        // input generation, hit tests, audio events or authoritative simulation.
        let local_draw = if let PlayScene::Guest(view) = &mut scene {
            view.local_draw_pose(std::time::Instant::now(), player_move_dir,
                allow_play_input && menu.settings.control_scheme == crate::render::main_menu::BossControlScheme::DirectKeyboard)
        } else { Default::default() };
        world_cam.target = local_draw.camera_target(follow_boss, world_cam.target);
        cam_pos = world_cam.target;
        set_camera(&world_cam);
        let frame = scene.render_frame().with_local_draw(local_draw);
        let epoch = match &scene {
            PlayScene::Guest(view) => Some(view.effects.hud_epoch()),
            PlayScene::Authority(..) => None,
        };
        if epoch != hud_epoch {
            boss_walks = render::sprites::WalkCycles::default();
            crate::render::ui::reset_health(&mut boss_hud, &mut director_hud);
            hud_epoch = epoch;
        }
        let sample = matches!(scene, PlayScene::Authority(..)).then(|| sim_accumulator.render_fraction());
        boss_walks.present_with_pose(frame.state.bosses, frame.local_draw, sample, frame_dt, is_running && !is_paused && !scene.paused());
        render::renderer::render_world_with_walks(
            &frame, &fonts, &textures, cam_pos, cam_zoom, Some(&boss_walks),
        );

        // Призрак Структуры при интерактивном режиме установки
        if placement_mode != PlacementMode::None && let PlayScene::Authority(world, _) = &scene {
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
        crate::render::ui::update_hud_bindings(&mut boss_hud, &mut director_hud, &menu.settings, menu.settings_revision);
        let ui_interaction = crate::render::settings::live_hud(pause_open || is_paused || scene.paused(), || {
            match game_role {
                crate::render::main_menu::GameRole::Director => {
                    render_ui(&frame, &clock, &fonts, cam_pos, cam_zoom, &textures, audio.is_muted, audio.get_current_track_title(), &mut director_hud)
                }
                crate::render::main_menu::GameRole::Boss => {
                    crate::render::ui::draw_floaters(&frame, &fonts, cam_pos, cam_zoom, true);
                    crate::render::ui::render_boss_ui(&frame.state, &clock, &fonts, &textures, audio.is_muted, audio.get_current_track_title(), menu.settings.control_scheme, cam_pos, cam_zoom, &mut boss_hud)
                }
            }
        });

        if placement_mode != PlacementMode::None {
            let banner_w = 490.0;
            let banner_h = 32.0;
            let banner_x = (screen_w - banner_w) * 0.5;
            let banner_y = 12.0;
            draw_rectangle(banner_x, banner_y, banner_w, banner_h, Color::new(0.08, 0.08, 0.16, 0.95));
            draw_rectangle_lines(banner_x, banner_y, banner_w, banner_h, 2.0, GOLD);
            let text = match placement_mode {
                PlacementMode::Altar => "Установка алтаря: ЛКМ поставить · Esc отменить",
                PlacementMode::Wall => "Установка баррикады: ЛКМ поставить · ПКМ / Esc отменить",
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
        if ui_interaction.chosen_perk.is_some() {
            let choice_idx = ui_interaction.chosen_perk_index.unwrap_or(0);
            if net_driver.is_network_client() {
                if net_driver.lock().is_network_connected() {
                    if let Some(player_id) = net_driver.assigned_player_id() {
                        net_driver.send_command(Command::SelectPerk { player_id, choice_index: choice_idx });
                    }
                }
            } else if let PlayScene::Authority(world, presentation) = &mut scene {
                execute_command_with_presentation(presentation, world, Command::SelectPerk { player_id: my_player_id, choice_index: choice_idx });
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

        if !pause_open && !modal_active {
            if ui_interaction.toggle_control_scheme {
                menu.toggle_control_scheme();
                let mode_name = menu.settings.boss_controls_hint();
                scene.add_floating_text(scene.focus().boss_pos, mode_name, GOLD, 1.4);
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
            if (ui_interaction.start_wall_placement || (!pause_captures_keys && menu.settings.pressed(Hotkey::Wall))) && !net_driver.is_network_client() {
                placement_mode = PlacementMode::Wall;
                audio.handle_event(crate::audio::AudioEvent::UiClick);
            }
        }

        // Логика перемещения карты или подтверждения установки Структуры
        // Resolve ownership at the press, before any placement command. HUD and
        // minimap stay available while building, but cannot place the structure.
        let director = game_role == crate::render::main_menu::GameRole::Director;
        let minimap = director.then(|| crate::render::ui::director_minimap_rect(vec2(screen_w, screen_h)));
        let blocked = pause_open || modal_active || is_game_over || is_paused || scene.paused()
            || show_codex || active_dossier_tier.is_some() || active_item_inspection.is_some()
            || (!director && (scene.focus().level_up_options.is_some() || ui_interaction.chosen_perk.is_some()));
        let building = placement_mode != PlacementMode::None;
        let field_press = !ui_interaction.is_mouse_over_ui
            && !minimap.is_some_and(|rect| rect.contains(pointer.origin.unwrap_or(pointer.cursor)));
        if blocked || is_key_pressed(KeyCode::Escape) || menu.settings.pressed(Hotkey::CameraCenter) {
            camera_drag.cancel();
        } else {
            if building {
                camera_drag.cancel_field();
            }
            if let Some(target) = camera_drag.update(pointer, minimap, !building && field_press, cam_pos, cam_zoom) {
                cam_pos = target;
                follow_boss = false;
            }
        }
        if building && let PlayScene::Authority(world, presentation) = &mut scene {
            if !pause_captures_keys && (is_key_pressed(KeyCode::Escape) || is_mouse_button_pressed(MouseButton::Right)) {
                placement_mode = PlacementMode::None;
                audio.handle_event(crate::audio::AudioEvent::UiClick);
            } else if !blocked && field_press && let Some(start) = pointer.origin {
                let world_click = world_cam.screen_to_world(start);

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
                            presentation.add_floating_text(clamped_click, "Нельзя построить здесь!".to_string(), RED, 1.2);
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
                            presentation.add_floating_text(clamped_click, "Нельзя построить здесь!".to_string(), RED, 1.2);
                        }
                    }
                    PlacementMode::None => {}
                }
            }
        }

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
            let description = if net_driver.is_networked() {
                net_driver.lock().network_label().to_owned()
            } else {
                String::new()
            };
            let action = pause_menu.draw(&fonts, &mut audio, &mut menu, crate::render::settings::PauseStatus {
                networked: net_driver.is_networked(),
                guest: net_driver.is_network_client(),
                confirmed: scene.paused(),
                description: &description,
                invitation: net_driver.invitation_code(),
            });
            match action {
                crate::render::settings::SettingsAction::Resume => {
                    request_match_pause(&mut scene, &mut *net_driver.lock(), &mut is_paused, my_player_id, false);
                }
                crate::render::settings::SettingsAction::Restart if !net_driver.is_network_client() => {
                    scene.restart(&mut *net_driver.lock(), &menu.settings, game_role, boss_model.as_ref());
                    boss_walks = render::sprites::WalkCycles::default();
                    crate::render::ui::reset_health(&mut boss_hud, &mut director_hud);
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
                boss_walks = render::sprites::WalkCycles::default();
                crate::render::ui::reset_health(&mut boss_hud, &mut director_hud);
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
                if !pause_captures_keys && menu.settings.pressed(Hotkey::CopyInvite) {
                    macroquad::miniquad::window::clipboard_set(code);
                    invitation_copied_until = get_time() + 3.0;
                }
                let invite_hint = format!("{} · Скопировать приглашение", menu.settings.hotkey_name(Hotkey::CopyInvite));
                draw_status(if get_time() < invitation_copied_until {
                    "Приглашение скопировано"
                } else { &invite_hint });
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
            pointer.cursor,
            pointer.down,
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
    settings: &crate::render::main_menu::PlayerSettings,
    cam_pos: &mut Vec2,
    cam_zoom: &mut f32,
    follow_boss: &mut bool,
    boss_pos: Vec2,
    dt: f32,
) {
    use crate::render::main_menu::Hotkey;
    let mut move_dir = Vec2::ZERO;

    if settings.down(Hotkey::CameraUp) {
        move_dir.y -= 1.0;
    }
    if settings.down(Hotkey::CameraDown) {
        move_dir.y += 1.0;
    }
    if settings.down(Hotkey::CameraLeft) {
        move_dir.x -= 1.0;
    }
    if settings.down(Hotkey::CameraRight) {
        move_dir.x += 1.0;
    }

    if move_dir.length_squared() > 0.0 {
        *follow_boss = false;
        let speed = if settings.down(Hotkey::CameraFast) { 1600.0 } else { 850.0 };
        *cam_pos += move_dir.normalize() * (speed * dt / *cam_zoom);
    }

    // Центрирование камеры на боссе: Пробел (Space)
    if settings.pressed(Hotkey::CameraCenter) {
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
    *cam_pos = camera_input::clamp_camera(*cam_pos);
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
    use crate::render::main_menu::{BossControlScheme, Hotkey, PlayerControl};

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

                scene.queue_boss_waypoint(target_point, settings.down(Hotkey::BossQueue));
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
    world.bosses.boss_name[0] = match role {
        crate::render::main_menu::GameRole::Director => "Соло-Босс".to_string(),
        crate::render::main_menu::GameRole::Boss => settings.nickname.chars().take(32).collect(),
    };
    world.bosses.boss_skin[0] = settings.skin % 5;
    world.bosses.human_controlled[0] = role == crate::render::main_menu::GameRole::Boss;
}

fn handle_player_input(world: &World, driver: &mut impl NetworkDriver, settings: &crate::render::main_menu::PlayerSettings) {
    use crate::render::main_menu::{Hotkey, MOB_SLOTS};
    if let Some(director) = world.directors.first() {
        let is_shift = settings.down(Hotkey::MaxBatch);
        let is_ctrl = settings.down(Hotkey::AltarMode);

        // Переключение страницы мобов Директора: клавиши [1], [2], [3] и [Tab]
        if settings.pressed(Hotkey::PageNext) {
            let next_page = (director.mob_page + 1) % 3;
            driver.send_command(Command::SetMobPage { director_id: director.id, page: next_page });
        }
        if settings.pressed(Hotkey::Page1) {
            driver.send_command(Command::SetMobPage { director_id: director.id, page: 0 });
        }
        if settings.pressed(Hotkey::Page2) {
            driver.send_command(Command::SetMobPage { director_id: director.id, page: 1 });
        }
        if settings.pressed(Hotkey::Page3) {
            driver.send_command(Command::SetMobPage { director_id: director.id, page: 2 });
        }

        if !is_ctrl {
            // 1. Горячие клавиши Q, W, E, R, A, S, D, F для спавна отрядов
            // (Shift = спавн на все деньги)
            for (i, action) in MOB_SLOTS.into_iter().enumerate() {
                if settings.pressed(action) {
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
            if settings.pressed(Hotkey::Grade1) {
                if is_shift {
                    driver.send_command(Command::UpgradeDirectorGradeMax { director_id: director.id, grade_type: 0 });
                } else {
                    driver.send_command(Command::UpgradeDirectorGrade { director_id: director.id, grade_type: 0 });
                }
            }
            if settings.pressed(Hotkey::Grade2) {
                if is_shift {
                    driver.send_command(Command::UpgradeDirectorGradeMax { director_id: director.id, grade_type: 1 });
                } else {
                    driver.send_command(Command::UpgradeDirectorGrade { director_id: director.id, grade_type: 1 });
                }
            }
            if settings.pressed(Hotkey::Grade3) {
                if is_shift {
                    driver.send_command(Command::UpgradeDirectorGradeMax { director_id: director.id, grade_type: 2 });
                } else {
                    driver.send_command(Command::UpgradeDirectorGrade { director_id: director.id, grade_type: 2 });
                }
            }
        }
    }
}

fn try_summon_squad(director: crate::ecs::directors::DirectorRef<'_>, tier: u8, driver: &mut impl NetworkDriver) {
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
fn step_runtime_world_tick_with_presentation(
    presentation: &mut dyn PresentationSink,
    world: &mut World,
    game_role: crate::render::main_menu::GameRole,
    director_model: &crate::ai::models::DirectorModel,
    input: BossInput,
) -> Option<tick::TickSummary> {
    let local_boss = game_role == crate::render::main_menu::GameRole::Boss;
    tick::step_match_with_presentation(
        presentation,
        world,
        local_boss.then_some(input),
        |world, presentation| {
            if local_boss {
                crate::ai::simulation::update_director_policy_with_presentation(presentation, world, world.game_time, director_model);
            }
        },
    )
}

fn advance_runtime_frame_with_presentation<P: PresentationSink>(
    presentation: &mut P,
    world: &mut World,
    accumulator: &mut FrameTickAccumulator,
    elapsed_secs: f32,
    game_role: crate::render::main_menu::GameRole,
    director_model: &crate::ai::models::DirectorModel,
    input: &mut BossInput,
    mut before_tick: impl FnMut(&mut World, &mut P),
    mut on_tick: impl FnMut(&mut World, &mut P, tick::TickSummary),
) {
    for _ in 0..accumulator.advance_frame(elapsed_secs) {
        before_tick(world, presentation);
        let tick_input = BossInput { dash: std::mem::take(&mut input.dash), ..*input };
        let metric_start = crate::network::wan_metrics_enabled().then(std::time::Instant::now);
        let Some(summary) = step_runtime_world_tick_with_presentation(presentation, world, game_role, director_model, tick_input) else {
            accumulator.reset();
            break;
        };
        if let Some(start) = metric_start {
            eprintln!("[wan11_3] event=host_tick tick={} elapsed_us={}", world.simulation_tick, start.elapsed().as_micros());
        }
        on_tick(world, presentation, summary);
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
fn apply_pending_frame_commands_with_presentation(
    presentation: &mut dyn PresentationSink,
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
                let accepted = apply_remote_action_with_presentation(presentation, world, player_id, action_id, action);
                if crate::network::wan_metrics_enabled() {
                    eprintln!("[wan11_3] event=host_action kind={} slot={player_id} id={action_id} accepted={accepted} tick={}",
                        crate::network::metric_action_kind(action), world.simulation_tick);
                }
                if accepted && let PlayerAction::Pause { paused } = action {
                    *local_pause = paused;
                }
                driver.finish_remote_action(player_id, action_id, accepted);
            }
            _ => execute_command_with_presentation(presentation, world, command),
        }
    }
}

#[cfg(test)]
fn step_runtime_world_tick(
    world: &mut World,
    game_role: crate::render::main_menu::GameRole,
    director_model: &crate::ai::models::DirectorModel,
    input: BossInput,
) -> Option<tick::TickSummary> {
    step_runtime_world_tick_with_presentation(&mut NoPresentation, world, game_role, director_model, input)
}

#[cfg(test)]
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
    advance_runtime_frame_with_presentation(
        &mut NoPresentation, world, accumulator, elapsed_secs, game_role, director_model, input,
        |world, _| before_tick(world), |world, _, summary| on_tick(world, summary),
    );
}

#[cfg(test)]
fn apply_pending_frame_commands(
    world: &mut World,
    driver: &mut impl NetworkDriver,
    local_pause: &mut bool,
    batch: &mut Vec<Command>,
) {
    apply_pending_frame_commands_with_presentation(&mut NoPresentation, world, driver, local_pause, batch);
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
    } else if let PlayScene::Authority(world, _) = scene {
        apply_match_pause(world, player_id, paused);
        *local_pause = paused;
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
        PlayScene::Authority(world, _) => format!("{:.0}", world.total_damage_dealt_to_boss),
        PlayScene::Guest(_) => "—".to_owned(),
    };
    let director = world.directors.first();
    let total_spawned = director.map(|d| d.total_mobs_spawned).unwrap_or(0);
    let total_spent = director.map(|d| d.total_points_spent).unwrap_or(0.0);
    let final_income = director.map(|d| d.income_rate).unwrap_or(0.0);

    let stats = [
        format!("Время выживания босса: {}", clock.formatted_elapsed()),
        format!("Финальный уровень босса: {}", world.bosses.boss_inventory[0].level),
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

#[cfg(test)]
mod runtime_tick_tests {
    use super::*;

    #[test]
    fn authority_rejects_invalid_commands_and_normalizes_large_finite_directions() {
        let mut world = World::seeded(7, true);
        let director_id = world.directors.id[0];
        world.directors.points[0] = 1_000.0;
        for pos in [vec2(f32::NAN, 50.0), vec2(50.0, f32::INFINITY), vec2(-1.0, 1.0), vec2(MAP_WIDTH + 1.0, 1.0)] {
            for structure_type in [STRUCTURE_WALL, structure_type_for_altar_tier(1)] {
                execute_command(&mut world, Command::PlaceStructure { director_id, structure_type, pos: pos.into() });
            }
        }
        execute_command(&mut world, Command::SpawnSquad { director_id, tier: 0 });
        execute_command(&mut world, Command::SpawnSquadMax { director_id, tier: 255 });
        execute_command(&mut world, Command::JoinBoss { player_id: 9, name: "extra".into(), skin: 0, ready: true });
        execute_command(&mut world, Command::SetMobPage { director_id, page: 255 });
        assert!(world.structures.is_empty() && world.mobs.is_empty() && world.bosses.others().len() == 0);
        assert_eq!(world.directors.points[0], 1_000.0);
        assert_eq!(world.directors.mob_page[0], 0);

        execute_command(&mut world, Command::BossInput {
            player_id: 1, move_dir: vec2(f32::MAX, f32::MAX).into(),
            aim_dir: vec2(-f32::MAX, f32::MAX).into(), dash_pressed: false,
        });
        let movement = world.bosses.input_move_dir[0];
        let aim = world.bosses.input_aim_dir[0];
        assert!(movement.is_finite() && (movement.length() - 1.0).abs() < 1e-6 && movement.x > 0.0);
        assert!(aim.is_finite() && (aim.length() - 1.0).abs() < 1e-6 && aim.x < 0.0);
        execute_command(&mut world, Command::BossInput {
            player_id: 1, move_dir: vec2(f32::NAN, 0.0).into(), aim_dir: Vec2::X.into(), dash_pressed: true,
        });
        assert_eq!(world.bosses.input_move_dir[0], movement);
        assert_eq!(world.bosses.input_aim_dir[0], aim);
        assert!(!world.bosses.input_dash_pressed[0]);

        let marker = world.queue_boss_waypoint(vec2(-10.0, 200.0), false).unwrap();
        assert_eq!(marker.pos, vec2(35.0, 200.0));
        assert!(world.queue_boss_waypoint(vec2(100.0, f32::NAN), false).is_none());
        assert_eq!(world.bosses.waypoints[0].len(), 1);
        assert_eq!(world.bosses.waypoints[0].front().copied(), Some(vec2(35.0, 200.0)));

        execute_command(&mut world, Command::PlaceStructure { director_id, structure_type: STRUCTURE_WALL, pos: Vec2::ZERO.into() });
        assert_eq!(world.structures.len(), 1, "the arena boundary is a valid placement input");
    }

    #[test]
    fn pending_commands_apply_before_ticks_even_while_paused() {
        let mut world = World::seeded(202, true);
        world.bosses.human_controlled[0] = true;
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
        assert!(world.bosses.input_dash_pressed[0]);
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
            world.bosses.human_controlled[0] = true;
            world.bosses.boss_pos[0] = Vec2::new(1000.0, 1000.0);
            let boss_pos = world.bosses.boss_pos[0];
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
                    world.bosses.boss_pos[0].x.to_bits(),
                    world.bosses.boss_pos[0].y.to_bits(),
                    world.bosses.boss_health[0].current.to_bits(),
                    world.bosses.boss_dash_cooldown[0].to_bits(),
                    world.bosses.boss_inventory[0].current_xp.to_bits(),
                    world.gems.len() as u32,
                ];
                for mob in world.mobs.iter() {
                    state.extend([mob.id as u32, mob.health.current.to_bits(), mob.pos.x.to_bits(), mob.pos.y.to_bits()]);
                }
                for projectile in world.projectiles.iter() {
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
        world.bosses.boss_pos[0] = Vec2::new(2000.0, 2000.0);
        world.bosses.boss_dash_cooldown[0] = 0.0;
        world.add_coop_boss(2, Vec2::new(2500.0, 2000.0), "Bot2".to_string(), 0);
        world.bosses.boss_dash_cooldown[1] = 1.0;
        world.bosses.boss_invulnerable_timer[1] = 0.25;

        let director_model = crate::ai::models::DirectorModel::default();
        step_runtime_world_tick(
            &mut world,
            crate::render::main_menu::GameRole::Boss,
            &director_model,
            BossInput { movement: Vec2::X, aim: Vec2::X, dash: true },
        ).unwrap();

        assert_eq!(world.simulation_tick, 1);
        assert!(
            world.bosses.boss_dash_cooldown[0] > 0.0 && world.bosses.boss_invulnerable_timer[0] > 0.0,
            "Player dash must activate inside 20Hz runtime tick"
        );
        assert!(
            (world.bosses.boss_dash_cooldown[1] - 0.95).abs() < 1e-4,
            "Runtime 20Hz tick must decrement AI co-op dash cooldown once by 0.05s, got {}",
            world.bosses.boss_dash_cooldown[1]
        );
        assert!(
            (world.bosses.boss_invulnerable_timer[1] - 0.20).abs() < 1e-4,
            "Runtime 20Hz tick must decrement AI co-op invuln once by 0.05s, got {}",
            world.bosses.boss_invulnerable_timer[1]
        );
    }
}
