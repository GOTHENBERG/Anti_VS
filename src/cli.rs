//! Console commands shared by the game and the autonomous CLI.
use crate::core::time::{BossDecisionInterval, MatchRules};

pub fn dispatch(args: &[String]) -> bool {
    #[cfg(feature = "state-observer")]
    if args.get(1).is_some_and(|arg| arg == "--audit-state-observer") {
        let [_, _, trace, legacy] = args else {
            eprintln!("--audit-state-observer TRACE.jsonl LEGACY.json");
            std::process::exit(2);
        };
        if let Err(error) = crate::replay_fixture::run_headless_observed(
            std::path::Path::new(trace), std::path::Path::new(legacy),
        ) {
            eprintln!("State observer: {error}");
            std::process::exit(1);
        }
        return true;
    }
    #[cfg(feature = "state-observer")]
    if args.get(1).is_some_and(|arg| arg == "--audit-compare-state-observer") {
        let [_, _, before, after] = args else {
            eprintln!("--audit-compare-state-observer BEFORE.jsonl AFTER.jsonl");
            std::process::exit(2);
        };
        match crate::ecs::observer::compare_files(
            std::path::Path::new(before), std::path::Path::new(after), std::io::stdout().lock(),
        ) {
            Ok(true) => {},
            Ok(false) => std::process::exit(3),
            Err(error) => { eprintln!("State observer compare: {error}"); std::process::exit(1); }
        }
        return true;
    }
    #[cfg(feature = "state-observer")]
    if args.get(1).is_some_and(|arg| arg == "--audit-state-observer-effects") {
        let [_, _, output] = args else {
            eprintln!("--audit-state-observer-effects OUTPUT.json");
            std::process::exit(2);
        };
        if let Err(error) = crate::ecs::observer::write_effect_probe(std::path::Path::new(output)) {
            eprintln!("State observer effects: {error}");
            std::process::exit(1);
        }
        return true;
    }
    if let Some(index) = args.iter().position(|arg| arg == "--audit-replay")
        && args.get(index + 1).is_some_and(|mode| mode == "headless")
    {
        let Some(output) = args.get(index + 2) else {
            eprintln!("--audit-replay requires an output path");
            std::process::exit(2);
        };
        if let Err(error) = crate::replay_fixture::run_headless(std::path::Path::new(output)) {
            eprintln!("Headless replay: {error}");
            std::process::exit(1);
        }
        return true;
    }
    if let Some(index) = args.iter().position(|arg| arg == "--training-schedule") {
        let Some(path) = args.get(index + 1) else {
            eprintln!("Укажите путь к журналу после --training-schedule.");
            std::process::exit(2);
        };
        if let Err(error) = crate::ai::training_journal::export_schedule(
            std::path::Path::new(path),
            std::io::stdout().lock(),
        ) {
            eprintln!("Не удалось прочитать расписание из {path} — {error}");
            std::process::exit(1);
        }
        return true;
    }
    // Оценка политик на фиксированной Контрольной Лиге
    if args.iter().any(|a| a == "--control-league") {
        crate::ai::trainer::run_control_league_cli(args.iter().any(|a| a == "--holdout"));
        return true;
    }

    // Экспорт реального лога пространственных кадров (spatial frames) из headless-симуляции
    // Supports: --export-frames [duration_per_match] [out_path]
    if let Some(pos) = args
        .iter()
        .position(|a| a == "--export-frames" || a == "--dump-frames")
    {
        let duration = args
            .get(pos + 1)
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(90.0);
        let out_path = args
            .get(pos + 2)
            .cloned()
            .unwrap_or_else(|| "data/headless_frames.json".to_string());
        export_frames_cli(duration, &out_path);
        return true;
    }

    // Режим автономного со-эволюционного обучения ботов (Self-Play Training)
    // Supports --train [generations] [population] [duration] [--bosses N] [--think-ms 50..200] [--clean / --reset]
    //          [--seed U64] [--seeds s1,s2,...] [--force-promote] [--island NAME] [--exchange PATH] [--migrate-every N].
    if let Some(pos) = args.iter().position(|a| a == "--train") {
        let generations = args.get(pos + 1).and_then(|s| s.parse().ok()).unwrap_or(8);
        let population = args.get(pos + 2).and_then(|s| s.parse().ok()).unwrap_or(8);
        let boss_count = args
            .iter()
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
        let round_duration =
            if let Some(cap_pos) = args.iter().position(|a| a == "--cap" || a == "--duration") {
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
            )
            .map(|_| ())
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
        return true;
    }

    false
}

fn export_frames_cli(duration: f32, out_path: &str) {
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use std::io::Write;

    println!("============================================================");
    println!(" [SPATIAL DATASET EXPORTER] Starting Headless Simulation...");
    let rules = MatchRules::with_cap_seconds(duration);
    println!(
        " Target match duration per seed: {:.2}s",
        rules.cap_seconds()
    );

    let (boss_model, director_model) = crate::ai::load_trained_models();
    let boss_model = boss_model.unwrap_or_default();
    let director_model = director_model.unwrap_or_default();

    let seeds = [42u64, 1337u64, 2026u64, 777u64, 9999u64];
    let mut all_frames: Vec<Vec<[usize; 2]>> = Vec::new();
    let mut total_coords = 0usize;
    let mut min_cells_in_frame = usize::MAX;
    let mut max_cells_in_frame = 0usize;

    for (i, &seed) in seeds.iter().enumerate() {
        println!(
            " -> Running match {}/{} (seed: {})...",
            i + 1,
            seeds.len(),
            seed
        );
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
    println!(
        " Cells per frame: min={}, max={}, avg={:.1}",
        min_cells_in_frame, max_cells_in_frame, avg_cells
    );

    // Ensure output parent directory exists
    if let Some(parent) = std::path::Path::new(out_path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let json_bytes = serde_json::to_vec(&all_frames).expect("Failed to serialize frames to JSON");
    std::fs::write(out_path, &json_bytes).expect("Failed to write JSON file");
    println!(
        " Saved raw JSON: {} ({:.2} MB)",
        out_path,
        json_bytes.len() as f64 / (1024.0 * 1024.0)
    );

    // Also write .gz compressed version
    let gz_path = format!("{}.gz", out_path);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(&json_bytes)
        .expect("Failed to compress JSON");
    let gz_bytes = encoder.finish().expect("Failed to finish gzip");
    std::fs::write(&gz_path, &gz_bytes).expect("Failed to write GZ file");
    println!(
        " Saved compressed GZ: {} ({:.2} KB)",
        gz_path,
        gz_bytes.len() as f64 / 1024.0
    );
    println!("============================================================");
}
