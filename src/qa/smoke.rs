//! Drive the same in-window input router with button centres, not direct commands.
use super::*;
use Op::*;

enum Input {
    Click(Op),
    Key(KeyCode),
    Point(f32, f32),
    Wait(usize),
    Until(u32),
    Snap(&'static str),
}
pub(super) async fn run(r: &mut Room) {
    use Input::*;
    let out = std::path::PathBuf::from(format!("qa-smoke-{}", std::process::id()));
    std::fs::create_dir(&out).expect("fresh QA evidence folder");
    assert!(
        r.fonts.text_font.is_some() && r.textures.skeleton.is_some() && r.audio.boss_hit.is_some()
    );
    assert!(r.audio.is_muted);
    director_path(r, &out).await;
    let plan = [
        Wait(4),
        Click(Scene(3)),
        Snap("scene"),
        Click(Tab(1)),
        Click(Tier(7)),
        Snap("horde"),
        Click(Spawn),
        Click(Inspect),
        Click(Tab(6)),
        Click(Status(3)),
        Snap("effects"),
        Click(Sound(1)),
        Click(Tab(0)),
        Click(Scene(0)),
        Key(KeyCode::N),
        Click(Role),
        Click(Tab(2)),
        Click(Souls(1000)),
        Click(Grade(0, false)),
        Click(Tab(1)),
        Click(Tier(1)),
        Click(Squad(false)),
        Click(Purge),
        Click(Tab(3)),
        Point(0.798, 0.465),
        Click(Build(true, true)),
        Click(Row),
        Click(Cycle),
        Key(KeyCode::N),
        Click(Locate),
        Snap("obelisk"),
        Click(Breach),
        Key(KeyCode::N),
        Click(Tab(0)),
        Click(Role),
        Click(Scene(1)),
        Click(Tab(4)),
        Click(Shot(true)),
        Key(KeyCode::N),
        Click(Barrier),
        Click(Shot(true)),
        Key(KeyCode::N),
        Snap("boss"),
        Click(Heal),
        Click(Tab(5)),
        Click(Level),
        Snap("perks"),
        Click(Pick(0)),
        Click(Learn),
        Click(Upgrade),
        Click(Tab(0)),
        Click(Scene(5)),
        Click(Tab(4)),
        Click(Guard),
        Click(Tab(6)),
        Click(Readout),
        Key(KeyCode::Space),
        Until(120),
        Key(KeyCode::Space),
        Snap("perf"),
        Click(Tab(7)),
        Snap("log"),
        Key(KeyCode::F1),
        Key(KeyCode::F1),
        Key(KeyCode::F5),
    ];
    let mut clicks = 0;
    let mut keys = 0;
    let mut snaps = 0;
    for (index, input) in plan.into_iter().enumerate() {
        let mut pad = Pad::default();
        let expected = match input {
            Until(tick) => {
                for _ in 0..10000 {
                    if r.lab.world.simulation_tick >= tick || r.lab.paused {
                        break;
                    }
                    r.frame(Pad::default(), get_frame_time());
                    next_frame().await;
                }
                assert!(
                    r.lab.world.simulation_tick >= tick,
                    "early stop: tick={} hp={}",
                    r.lab.world.simulation_tick,
                    r.lab.world.bosses.boss_health[0].current
                );
                continue;
            }
            Wait(n) => {
                for _ in 0..n {
                    r.frame(Pad::default(), get_frame_time());
                    next_frame().await;
                }
                continue;
            }
            Snap(name) => {
                r.frame(pad, get_frame_time());
                get_screen_data().export_png(out.join(format!("{name}.png")).to_str().unwrap());
                println!(
                    "SNAP {name} tick={} hp={:.2} mobs={} structures={} role={} pack={}",
                    r.lab.world.simulation_tick,
                    r.lab.world.bosses.boss_health[0].current,
                    r.lab.world.mobs.len(),
                    r.lab.world.structures.len(),
                    if r.lab.player() { "boss" } else { "director" },
                    r.textures.mob_pack_version()
                );
                match name {
                    "horde" => assert_eq!(r.lab.world.mobs.len(), 18),
                    "effects" => assert_eq!(r.lab.world.mobs.len(), 26),
                    "boss" => assert!(r.lab.world.total_damage_dealt_to_boss > 0.),
                    "obelisk" => assert!(r.lab.world.structures.iter().any(|s| s.structure_type
                        == crate::content::structures::STRUCTURE_OBELISK
                        && s.is_active)),
                    "perks" => assert!(r.lab.world.bosses.level_up_options[0].is_some()),
                    "perf" => {
                        assert!(r.lab.paused && !r.lab.probe.ticks.is_empty());
                        println!(
                            "METRIC tick_count={} tick_ms={:?} frame_intervals={} frame_ms={:?}",
                            r.lab.probe.ticks.len(),
                            Probe::quantiles(&r.lab.probe.ticks),
                            r.lab.probe.frames.len(),
                            Probe::quantiles(&r.lab.probe.frames)
                        );
                    }
                    _ => {}
                }
                snaps += 1;
                next_frame().await;
                continue;
            }
            Click(op) => {
                let rect = r
                    .tray
                    .buttons
                    .iter()
                    .find(|(button, _)| *button == op)
                    .unwrap_or_else(|| panic!("Missing button {op:?}"))
                    .1;
                pad.cursor = vec2(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
                pad.click = true;
                clicks += 1;
                Some(op)
            }
            Key(key) => {
                pad.key = Some(key);
                keys += 1;
                hotkey(key, r.tray.tab)
            }
            Point(x, y) => {
                pad.cursor = vec2(screen_width() * x, screen_height() * y);
                pad.alt = true;
                pad.click = true;
                clicks += 1;
                None
            }
        };
        let actual = r.frame(pad, get_frame_time());
        assert_eq!(actual, expected, "step {index}");
        println!("STEP {index}: {actual:?} {:?}", r.lab.log.front());
        if actual == Some(Barrier) {
            assert_eq!(r.lab.world.bosses.boss_health[0].current, 1200.);
            assert_eq!(r.lab.world.bosses.boss_inventory[0].astral_cloak_charges, 0);
        }
        if actual == Some(Role) {
            println!("role boss={}", r.lab.player());
        }
        if actual == Some(Squad(false)) {
            assert!(!r.lab.world.mobs.is_empty());
        }
        if actual == Some(Reset) {
            assert_eq!(r.lab.world.simulation_tick, 0);
        }
        assert!(
            r.lab.log.front().unwrap().0,
            "unexpected refusal: {actual:?}"
        );
        for (i, (_, b)) in r.tray.buttons.iter().enumerate() {
            assert!(
                b.x >= 0.
                    && b.y >= 0.
                    && b.right() < screen_width()
                    && b.bottom() < screen_height() - 75. * panel::scale()
                    && !b.overlaps(&r.tray.area())
            );
            assert!(
                r.tray
                    .buttons
                    .iter()
                    .skip(i + 1)
                    .all(|(_, other)| !b.overlaps(other))
            );
        }
        next_frame().await;
    }
    println!(
        "QA_SMOKE_PASS clicks={clicks} keys={keys} screenshots={snaps} folder={}",
        out.display()
    );
}

async fn frame(r: &mut Room, pad: Pad) {
    r.frame(pad, 1. / 60.);
    next_frame().await;
}
async fn hit(r: &mut Room, point: Vec2) {
    frame(
        r,
        Pad {
            cursor: point,
            click: true,
            pointer: PointerFrame {
                pressed: true,
                released: true,
                cursor: point,
                origin: Some(point),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .await;
}
async fn button(r: &mut Room, op: Op) {
    let rect = r
        .tray
        .buttons
        .iter()
        .find(|(v, _)| *v == op)
        .unwrap_or_else(|| panic!("no {op:?}"))
        .1;
    hit(r, rect.center()).await;
}
async fn key(r: &mut Room, key: KeyCode) {
    frame(
        r,
        Pad {
            key: Some(key),
            ..Default::default()
        },
    )
    .await;
}
async fn snap(r: &mut Room, out: &std::path::Path, name: &str) {
    r.frame(Pad::default(), 1. / 60.);
    let image = get_screen_data();
    let area = r.tray.area();
    let scale = (area.w / 960.).min(area.h / 540.).min(1.);
    // Pixel proof that the green HP bar sits exactly at its hit-test location.
    let probe = vec2(area.center().x - 259. * scale, area.y + 22. * scale);
    // get_screen_data is bottom-up; export_png flips it on write.
    let c = image.get_pixel(probe.x as u32, image.height as u32 - 1 - probe.y as u32);
    assert!(
        c.g > c.r + 0.15 && c.g > 0.44,
        "Health anchor {name}: {probe:?} {c:?}"
    );
    image.export_png(out.join(format!("{name}.png")).to_str().unwrap());
    println!(
        "DIRECTOR {name} screen={}x{} hidden={} hp={:.2} mobs={} souls={:.1} tick={} role={} last={:?}",
        screen_width(),
        screen_height(),
        r.tray.hidden,
        r.lab.world.bosses.boss_health[0].current,
        r.lab.world.mobs.len(),
        r.lab.world.directors.points[0],
        r.lab.world.simulation_tick,
        if r.lab.player() { "boss" } else { "director" },
        r.lab.log.front()
    );
    next_frame().await;
}
async fn director_path(r: &mut Room, out: &std::path::Path) {
    for _ in 0..4 {
        frame(r, Pad::default()).await;
    }
    assert!(r.tray.hidden && !r.lab.player() && r.lab.paused && r.tray.buttons.len() == 5);
    let start = vec2(screen_width(), screen_height());
    for size in [start, vec2(960., 540.), vec2(800., 450.), start] {
        request_new_screen_size(size.x, size.y);
        for _ in 0..16 {
            frame(r, Pad::default()).await;
            if vec2(screen_width(), screen_height()) == size && r.tray.drawn_size == size {
                break;
            }
        }
        assert_eq!(vec2(screen_width(), screen_height()), size);
        key(r, KeyCode::F5).await;
        for hidden in [true, false] {
            if !hidden {
                button(r, Panel).await;
            }
            assert_eq!(r.tray.hidden, hidden);
            let area = r.tray.area();
            let scale = (area.w / 960.).min(area.h / 540.).min(1.);
            let base = vec2(
                area.center().x - 329.5 * scale,
                area.bottom() - 160. * scale,
            );
            let card = base + vec2(40., 50.) * scale;
            let hp = vec2(area.center().x, area.y + 24. * scale);
            let altar = base + vec2(40., 113.) * scale;
            let map = director::map(area);
            let mark = r.lab.mark;
            let qa_tier = r.lab.tier;
            let w = r.lab.world.directors.points[0];
            let n = r.lab.world.mobs.len();
            hit(r, hp).await;
            hit(r, card + Vec2::X * 83. * scale).await;
            assert!(!r.lab.log.front().unwrap().0);
            assert_eq!(r.lab.world.mobs.len(), n);
            assert_eq!(r.lab.world.directors.points[0], w);
            hit(r, card).await;
            assert_eq!(r.lab.world.mobs.len(), n + 8);
            assert_eq!(r.lab.world.directors.points[0], w - 15.);
            assert_eq!(r.lab.tier, qa_tier);
            assert_eq!(r.lab.mark, mark);
            hit(r, base + vec2(625., -26.) * scale).await;
            assert_eq!(r.lab.world.directors.row(0).mob_page, 2);
            hit(r, card + Vec2::X * 7. * 83. * scale).await;
            assert_eq!(r.lab.world.mobs.len(), n + 8);
            assert_eq!(r.lab.mark, mark);
            key(r, KeyCode::Key1).await;
            assert_eq!(r.lab.world.directors.row(0).mob_page, 0);
            hit(r, map.point() + vec2(map.w * 0.25, map.h * 0.25)).await;
            assert!(!r.lab.follow);
            assert!(r.lab.cam.distance(vec2(MAP_WIDTH, MAP_HEIGHT) * 0.25) < 0.1);
            key(r, KeyCode::T).await;
            hit(r, altar).await;
            assert!(r.director.placing.is_none());
            assert_eq!(r.lab.world.simulation_tick, 0);
            snap(
                r,
                out,
                &format!("QA-{}-{}", size.x, if hidden { "compact" } else { "tools" }),
            )
            .await;
        }
        hit(r, {
            let area = r.tray.area();
            let scale = (area.w / 960.).min(area.h / 540.).min(1.);
            vec2(
                area.center().x - 289.5 * scale,
                area.bottom() - 110. * scale,
            )
        })
        .await;
        assert_eq!(r.lab.world.mobs.len(), 16);
        assert_eq!(r.lab.world.directors.points[0], 0.);
        assert!(!r.lab.log.front().unwrap().0);
        button(r, Panel).await;
    }
    button(r, Panel).await;
    button(r, Tab(2)).await;
    button(r, Souls(1000)).await;
    button(r, Unlock).await;
    button(r, Panel).await;
    let a = r.tray.area();
    let s = (a.w / 960.).min(a.h / 540.).min(1.);
    let base = vec2(a.center().x - 329.5 * s, a.bottom() - 160. * s);
    let altar = base + vec2(40., 113.) * s;
    let valid = a.center() + vec2(96., 26.);
    let mark = r.lab.mark;
    let structures = r.lab.world.structures.len();
    hit(r, altar).await;
    assert_eq!(r.director.placing, Some(1));
    hit(r, vec2(a.center().x, a.y + 24. * s)).await;
    assert_eq!(r.lab.world.structures.len(), structures);
    assert_eq!(r.director.placing, Some(1));
    frame(
        r,
        Pad {
            spawn: true,
            cursor: valid,
            ..Default::default()
        },
    )
    .await;
    assert!(r.director.placing.is_none());
    assert_eq!(r.lab.world.mobs.len(), 16);
    hit(r, altar).await;
    hit(r, valid).await;
    assert_eq!(r.lab.world.structures.len(), structures + 1);
    assert_eq!(r.lab.world.directors.points[0], 1000. - altar_cost(1));
    assert_eq!(r.lab.mark, mark);
    hit(r, altar).await;
    assert!(r.director.placing.is_none());
    assert!(!r.lab.log.front().unwrap().0);
    button(r, Panel).await;
    button(r, Tab(4)).await;
    button(r, Barrier).await;
    button(r, Shot(true)).await;
    button(r, Step(1)).await;
    assert_eq!(r.lab.world.simulation_tick, 1);
    assert_eq!(r.lab.world.bosses.boss_health[0].current, 1168.75);
    assert!(r.lab.paused);
    button(r, Tab(0)).await;
    button(r, Panel).await;
    snap(r, out, "Director-damage").await;
    hit(r, base + vec2(67., 11.) * s).await;
    assert!(r.director.modal.is_some());
    key(r, KeyCode::Escape).await;
    assert!(r.director.modal.is_none());
    assert_eq!(r.lab.world.simulation_tick, 1);
    key(r, KeyCode::F5).await;
    key(r, KeyCode::R).await;
    assert!(
        r.lab.world.mobs.is_empty() && !r.lab.log.front().unwrap().0,
        "R tried T04, no reset"
    );
    frame(
        r,
        Pad {
            key: Some(KeyCode::Q),
            shift: true,
            ..Default::default()
        },
    )
    .await;
    assert_eq!(r.lab.world.mobs.len(), 16);
    assert_eq!(r.lab.world.directors.points[0], 0.);
    // Both Shift routes must stop at 50 paid squads, with no debit for a 51st.
    for keyboard in [false, true] {
        key(r, KeyCode::F5).await;
        button(r, Panel).await;
        button(r, Tab(2)).await;
        button(r, Souls(1000)).await;
        button(r, Tab(0)).await;
        button(r, Panel).await;
        assert_eq!(r.lab.world.directors.points[0], 1030.);
        let cursor = base + vec2(40., 50.) * s;
        frame(
            r,
            Pad {
                key: keyboard.then_some(KeyCode::Q),
                shift: true,
                cursor,
                click: !keyboard,
                pointer: PointerFrame {
                    pressed: !keyboard,
                    released: !keyboard,
                    cursor,
                    origin: (!keyboard).then_some(cursor),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .await;
        let d = r.lab.world.directors.row(0);
        assert_eq!(r.lab.world.mobs.len(), 400);
        assert_eq!(d.total_points_spent, 750.);
        assert_eq!(d.points, 280.);
        println!("SHIFT_CAP_PASS keyboard={keyboard} squads=50 mobs=400 spent=750 points=280");
    }
    key(r, KeyCode::F5).await;
    button(r, Panel).await;
    button(r, Scene(3)).await;
    button(r, Tab(2)).await;
    button(r, Souls(1000)).await;
    button(r, Souls(1000)).await;
    button(r, Unlock).await;
    button(r, Tab(4)).await;
    button(r, Barrier).await;
    button(r, Shot(true)).await;
    button(r, Step(1)).await;
    button(r, Tab(0)).await;
    button(r, Zoom(-1)).await;
    button(r, Zoom(-1)).await;
    button(r, Zoom(-1)).await;
    button(r, Panel).await;
    for _ in 0..12 {
        frame(r, Pad::default()).await;
    }
    request_new_screen_size(1600., 900.);
    for _ in 0..6 {
        frame(r, Pad::default()).await;
    }
    snap(r, out, "Anti-VS-Director").await;
    button(r, Panel).await;
    snap(r, out, "Anti-VS-Director-Tools").await;
    button(r, Scene(6)).await;
    button(r, Panel).await;
    snap(r, out, "Anti-VS-Director-Altars").await;
    request_new_screen_size(start.x, start.y);
    for _ in 0..6 {
        frame(r, Pad::default()).await;
    }
    button(r, Panel).await;
    button(r, Role).await;
    assert!(r.lab.player());
    println!(
        "PAID_DIRECTOR_PASS authority HP placement cancel cooldown denial map tray modal pages shift"
    );
}
