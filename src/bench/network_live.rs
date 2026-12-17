//! Windowed host + live tick + real UDP guests; intentionally no guest GPU load.
use crate::{
    core::{spatial_grid::DEFAULT_SPATIAL_BACKEND, time::FrameTickAccumulator},
    ecs::systems::tick::BossInput,
    network::{
        client_projection::ClientProjection,
        driver::NetworkDriver,
        session::{GuestUpdate, UdpDriver, WindowNetwork},
    },
    protocol::commands::Command,
    render::{
        font::GameFonts, main_menu::GameRole, renderer::render_world, textures::GameTextures,
    },
};
use macroquad::prelude::*;
use serde_json::json;
use std::{
    fs::File,
    io::{self, Write},
    path::Path,
    time::{Duration, Instant},
};

struct Guest {
    net: WindowNetwork,
    view: ClientProjection,
    updates: usize,
    saw_projectiles: bool,
    saw_gems: bool,
}

fn quantile(values: &mut [f64], q: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_unstable_by(f64::total_cmp);
    values[((values.len().saturating_sub(1)) as f64 * q).round() as usize]
}

/// Each case records wall time, including presentation and all guest projections.
pub async fn run(output: &Path) -> io::Result<()> {
    let mut file = File::create(output)?;
    let fonts = GameFonts::load();
    let textures = GameTextures::load().await;
    let model = crate::ai::models::DirectorModel::default();
    let graphics = unsafe { get_internal_gl().quad_context.info() };
    writeln!(
        file,
        "{}",
        json!({"kind":"environment", "schema":1,
        "transport":"LAN/localhost", "guest_render":false, "host_render":true,
        "viewport":[screen_width(),screen_height()], "backend":format!("{:?}",graphics.backend),
        "gl_version":graphics.gl_version_string, "measured_seconds":6,
        "population":"initial count; live combat may change it", "zoom":0.25})
    )?;
    for boss_host in [false, true] {
        for guests in if boss_host { [1, 4, 7] } else { [1, 4, 8] } {
            for mobs in [0, 600, 20_000] {
                for spread in [false, true] {
                    #[cfg(feature = "audit12")]
                    if std::env::args().any(|a| a == "--audit12-dense") && (boss_host || guests != 8 || mobs != 20_000) { continue; }
                    if std::env::args().any(|arg| arg == "--audit-network-live-full-room")
                        && !(mobs == 20_000 && spread && guests == if boss_host { 7 } else { 8 })
                    {
                        continue;
                    }
                    let role = if boss_host {
                        GameRole::Boss
                    } else {
                        GameRole::Director
                    };
                    let mut driver = UdpDriver::host("127.0.0.1:0")?;
                    if boss_host {
                        driver.reserve_primary_boss();
                    }
                    let addr = driver.host_local_addr().unwrap();
                    let host = WindowNetwork::start(driver)?;
                    let mut peers = (0..guests)
                        .map(|i| {
                            Ok(Guest {
                                net: WindowNetwork::start(UdpDriver::client(
                                    addr,
                                    format!("Load{i}"),
                                    0,
                                )?)?,
                                view: ClientProjection::default(),
                                updates: 0,
                                saw_projectiles: false,
                                saw_gems: false,
                            })
                        })
                        .collect::<io::Result<Vec<_>>>()?;
                    let bosses = guests + usize::from(boss_host);
                    let mut world = super::populate_bench_world(
                        DEFAULT_SPATIAL_BACKEND,
                        mobs,
                        bosses,
                        super::MobLayout::DenseHorde,
                        false,
                        320,
                        350,
                    );
                    // No autonomous altars: the zero-mob fixture must begin empty.
                    world.structures.clear();
                    if spread {
                        spread_bosses(&mut world);
                    }
                    let mut presentation = crate::window_presentation::PresentationState::interactive();
                    let mut commands = Vec::new();
                    let mut paused = false;
                    // Join and apply a baseline before starting the live measured interval.
                    let join_start = Instant::now();
                    loop {
                        crate::apply_pending_frame_commands_with_presentation(
                            &mut presentation,
                            &mut world,
                            &mut *host.lock(),
                            &mut paused,
                            &mut commands,
                        );
                        host.lock().publish_snapshot(&world.replication_frame());
                        for p in &mut peers {
                            p.net.lock().present_guest(&mut p.view, Instant::now());
                        }
                        if peers
                            .iter()
                            .all(|p| p.view.ready() && p.net.lock().is_network_connected())
                            && world.bosses.iter().filter(|b| b.human_controlled).count() == guests
                        {
                            break;
                        }
                        if join_start.elapsed() > Duration::from_secs(12) {
                            return Err(io::Error::other(format!(
                                "join timeout: boss_host={boss_host} guests={guests} mobs={mobs} spread={spread}"
                            )));
                        }
                        clear_background(BLACK);
                        next_frame().await;
                    }
                    #[cfg(feature = "audit12")]
                    let initial_bytes = host.lock().audit12_counts().0;
                    let start = Instant::now();
                    let mut last = start;
                    let mut accumulator = FrameTickAccumulator::default();
                    let mut tick_ms = Vec::new();
                    let mut frame_ms = Vec::new();
                    let mut render_ms = Vec::new();
                    #[cfg(feature = "audit12")]
                    let mut age_ms = Vec::new();
                    let mut min_mobs = world.mobs.len();
                    let mut max_mobs = min_mobs;
                    let mut max_projectiles = 0;
                    let mut max_gems = 0;
                    let mut input = BossInput {
                        movement: Vec2::ZERO,
                        aim: Vec2::X,
                        dash: false,
                    };
                    let mut director_hud = crate::render::ui::DirectorHudCache::default();
                    let mut boss_hud = crate::render::ui::BossHudCache::default();
                    let mut captured = false;
                    while start.elapsed() < Duration::from_secs(6) {
                        let now = Instant::now();
                        let elapsed = (now - last).as_secs_f32();
                        last = now;
                        presentation.clear_transient_visuals();
                        for (i, p) in peers.iter_mut().enumerate() {
                            let mut net = p.net.lock();
                            if net.present_guest(&mut p.view, now) != GuestUpdate::Unchanged {
                                p.updates += 1;
                                let frame = p.view.render_frame();
                                p.saw_projectiles |= !frame.state.projectiles.is_empty();
                                p.saw_gems |= !frame.state.gems.is_empty();
                            }
                            #[cfg(feature = "audit12")]
                            age_ms.push(f64::from(world.simulation_tick.saturating_sub(p.view.simulation_tick)) * 50.0);
                            if let Some(id) = net.assigned_player_id() {
                                net.send_command(Command::BossInput {
                                    player_id: id,
                                    move_dir: vec2(
                                        (start.elapsed().as_secs_f32() + i as f32).sin(),
                                        0.0,
                                    )
                                    .into(),
                                    aim_dir: Vec2::X.into(),
                                    dash_pressed: false,
                                });
                            }
                        }
                        let tick_start = std::cell::Cell::new(Instant::now());
                        crate::advance_runtime_frame_with_presentation(
                            &mut presentation,
                            &mut world,
                            &mut accumulator,
                            elapsed,
                            role,
                            &model,
                            &mut input,
                            |w, presentation| {
                                tick_start.set(Instant::now());
                                crate::apply_pending_frame_commands_with_presentation(
                                    presentation,
                                    w,
                                    &mut *host.lock(),
                                    &mut paused,
                                    &mut commands,
                                );
                            },
                            |_, _, _| {
                                tick_ms.push(tick_start.get().elapsed().as_secs_f64() * 1000.0);
                            },
                        );
                        host.lock().publish_snapshot(&world.replication_frame());
                        min_mobs = min_mobs.min(world.mobs.len());
                        max_mobs = max_mobs.max(world.mobs.len());
                        max_projectiles = max_projectiles.max(world.projectiles.len());
                        max_gems = max_gems.max(world.gems.len());
                        let render_start = Instant::now();
                        clear_background(BLACK);
                        let center = world.bosses.boss_pos[0];
                        set_camera(&Camera2D {
                            target: center,
                            zoom: vec2(0.5 / screen_width(), -0.5 / screen_height()),
                            ..Default::default()
                        });
                        render_world(&presentation.authority_frame(&world), &fonts, &textures, center, 0.25);
                        set_default_camera();
                        let frame = presentation.authority_frame(&world);
                        let clock = crate::core::time::GameClock::from_world(&world);
                        if boss_host {
                            crate::render::ui::render_boss_ui(
                                &frame.state,
                                &clock,
                                &fonts,
                                &textures,
                                true,
                                "",
                                crate::render::main_menu::BossControlScheme::DirectKeyboard,
                                center,
                                0.25,
                                &mut boss_hud,
                            );
                        } else {
                            crate::render::ui::render_director_ui(
                                &frame,
                                &clock,
                                &fonts,
                                center,
                                0.25,
                                &textures,
                                true,
                                "",
                                true,
                                &mut director_hud,
                            );
                        }
                        fonts.draw_text(&format!("11.2 boss_host={boss_host} guests={guests} mobs={mobs} spread={spread} tick={}",world.simulation_tick),12.0,24.0,18.0,WHITE);
                        render_ms.push(render_start.elapsed().as_secs_f64() * 1000.0);
                        if !captured
                            && start.elapsed().as_secs_f32() > 5.8
                            && mobs == 20_000
                            && spread
                            && guests == if boss_host { 7 } else { 8 }
                        {
                            get_screen_data().export_png(
                                output
                                    .with_extension(if boss_host {
                                        "boss.png"
                                    } else {
                                        "director.png"
                                    })
                                    .to_str()
                                    .unwrap(),
                            );
                            captured = true;
                        }
                        next_frame().await;
                        frame_ms.push(now.elapsed().as_secs_f64() * 1000.0);
                    }
                    let mut assigned: Vec<_> = peers
                        .iter()
                        .filter_map(|p| p.net.lock().assigned_player_id())
                        .collect();
                    assigned.sort_unstable();
                    let expected: Vec<_> =
                        (1 + u8::from(boss_host)..=guests as u8 + u8::from(boss_host)).collect();
                    let passed = assigned == expected
                        && world.simulation_tick >= 60
                        && !tick_ms.is_empty()
                        && peers.iter().all(|p| {
                            p.view.simulation_tick >= world.simulation_tick.saturating_sub(20)
                                && p.updates >= 10
                                && p.saw_projectiles
                                && p.saw_gems
                        });
                    #[allow(unused_mut)]
                    let mut record = json!({"kind":"case","boss_host":boss_host,"guests":guests,
                        "initial_mobs":mobs,"spread":spread,"passed":passed,
                        "seconds":start.elapsed().as_secs_f64(),"ticks":world.simulation_tick,
                        "frames":frame_ms.len(),"min_mobs":min_mobs,"max_mobs":max_mobs,
                        "max_projectiles":max_projectiles,"max_gems":max_gems,
                        "tick_p95_ms":quantile(&mut tick_ms,0.95),"tick_p99_ms":quantile(&mut tick_ms,0.99),
                        "frame_p95_ms":quantile(&mut frame_ms,0.95),"render_p95_ms":quantile(&mut render_ms,0.95),
                        "host_status":host.lock().network_label(),
                        "peers":peers.iter().map(|p| json!({"id":p.net.lock().assigned_player_id(),
                            "tick":p.view.simulation_tick,"updates":p.updates,
                            "projectiles":p.saw_projectiles,"gems":p.saw_gems})).collect::<Vec<_>>()});
                    #[cfg(feature = "audit12")]
                    {
                        let (tx,deltas,retries,retained) = host.lock().audit12_counts();
                        record["replication"] = json!({"host_bytes":tx-initial_bytes,"deltas":deltas,"key_retries":retries,"retained_bytes":retained,"age_p95_ms":quantile(&mut age_ms,0.95)});
                    }
                    writeln!(file, "{record}")?;
                    file.flush()?;
                    println!("{record}");
                    if !passed {
                        return Err(io::Error::other("live case failed; see JSONL"));
                    }
                }
            }
        }
    }
    Ok(())
}

pub(super) fn spread_bosses(world: &mut crate::ecs::world::World) {
    let bosses = world.bosses.len();
    let old: Vec<_> = world.bosses.iter().map(|b| b.boss_pos).collect();
    let new: Vec<_> = (0..bosses)
        .map(|i| {
            vec2(
                2500.0 + (i % 4) as f32 * 6500.0,
                2500.0 + (i / 4) as f32 * 10_000.0,
            )
        })
        .collect();
    for (i, b) in world.bosses.iter_mut().enumerate() {
        *b.boss_pos = new[i];
    }
    for pos in world.mobs.positions_mut() {
        let i = old
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.distance_squared(*pos)
                    .total_cmp(&b.distance_squared(*pos))
            })
            .unwrap()
            .0;
        *pos += new[i] - old[i];
    }
    for (i, p) in world.projectiles.iter_mut().enumerate() {
        let shift = new[i % bosses] - old[i % bosses];
        *p.pos += shift;
        *p.prev_pos += shift;
    }
    for (i, g) in world.gems.iter_mut().enumerate() {
        *g.pos += new[i % bosses] - old[0];
    }
    world.rebuild_spatial_grid();
}
