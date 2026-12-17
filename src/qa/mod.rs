//! Standalone, explicit opt-in offline QA build; never routed via PlayScene.
use super::*;
mod director;
mod lab;
use crate::camera_input::PointerFrame;
mod panel;
mod smoke;
#[cfg(test)]
mod tests;
use crate::audio::AudioEvent;
use lab::{Lab, Op, Probe, Response};
const SOUNDS: &[AudioEvent] = AudioEvent::ALL;
fn admission(args: &[String]) -> Option<bool> {
    match args {
        [q] if q == "--qa" => Some(false),
        [q, s] if q == "--qa" && s == "--smoke" => Some(true),
        _ => None,
    }
}
pub(super) fn start() {
    let Some(smoke) = admission(&std::env::args().skip(1).collect::<Vec<_>>()) else {
        eprintln!("Offline QA only. Usage: Anti_VS_QA.exe --qa [--smoke]");
        std::process::exit(2);
    };
    let Some(root) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|s| s.to_owned()))
        .filter(|p| p.join("assets/mob_packs.bin").is_file())
        .or_else(|| {
            std::env::current_dir()
                .ok()
                .filter(|p| p.join("assets/mob_packs.bin").is_file())
        })
    else {
        eprintln!("Missing assets/mob_packs.bin");
        std::process::exit(3);
    };
    std::env::set_current_dir(root).expect("QA asset folder");
    let mut c = window_conf();
    c.window_title = "Anti_VS  /  Кулисы  —  QA · офлайн".into();
    c.high_dpi = false;
    macroquad::Window::from_config(c, run(smoke));
}

#[derive(Default)]
struct Pad {
    key: Option<KeyCode>,
    cursor: Vec2,
    click: bool,
    spawn: bool,
    pointer: PointerFrame,
    shift: bool,
    alt: bool,
    ctrl: bool,
    movement: Vec2,
    pan: Vec2,
    wheel: i32,
}
const HOTKEYS: &[KeyCode] = &[
    KeyCode::F2,
    KeyCode::F5,
    KeyCode::T,
    KeyCode::M,
    KeyCode::B,
    KeyCode::I,
    KeyCode::Z,
    KeyCode::X,
    KeyCode::C,
    KeyCode::Key1,
    KeyCode::Key2,
    KeyCode::Key3,
    KeyCode::Escape,
    KeyCode::F1,
    KeyCode::Space,
    KeyCode::N,
    KeyCode::Tab,
];
fn hotkey(key: KeyCode, tab: usize) -> Option<Op> {
    Some(match key {
        KeyCode::Space => Op::Pause,
        KeyCode::F1 => Op::Panel,
        KeyCode::N => Op::Step(1),
        KeyCode::F5 => Op::Reset,
        KeyCode::T => Op::Track,
        KeyCode::M => Op::ToggleSfx,
        KeyCode::LeftShift | KeyCode::RightShift => Op::Dash,
        KeyCode::F2 => Op::Tab((tab + 1) % 8),
        _ => return None,
    })
}
impl Pad {
    fn poll() -> Self {
        use KeyCode::*;
        let axis = |p, n| is_key_down(p) as i32 as f32 - is_key_down(n) as i32 as f32;
        let pointer = PointerFrame::poll();
        Self {
            key: HOTKEYS
                .iter()
                .chain(&director::SLOTS)
                .chain([&LeftShift, &RightShift])
                .copied()
                .find(|k| is_key_pressed(*k)),
            cursor: pointer.origin.unwrap_or(pointer.cursor),
            click: pointer.pressed,
            pointer,
            alt: is_key_down(LeftAlt) || is_key_down(RightAlt),
            ctrl: is_key_down(LeftControl) || is_key_down(RightControl),
            shift: is_key_down(LeftShift) || is_key_down(RightShift),
            spawn: is_mouse_button_pressed(MouseButton::Right),
            movement: vec2(axis(D, A), axis(S, W)).clamp_length_max(1.),
            pan: vec2(axis(Right, Left), axis(Down, Up)),
            wheel: mouse_wheel().1.clamp(-1., 1.).round() as i32,
        }
    }
}
struct Room {
    lab: Lab,
    tray: panel::Tray,
    director: director::Director,
    fonts: GameFonts,
    textures: GameTextures,
    audio: AudioManager,
}
impl Room {
    fn camera(&self) -> Camera2D {
        let lab = &self.lab;
        let area = self.tray.area();
        let center = if lab.follow { lab.tracked() } else { lab.cam };
        Camera2D {
            target: center - vec2(area.x, area.y) * 0.5 / lab.zoom,
            zoom: Vec2::splat(2. * lab.zoom) / vec2(screen_width(), screen_height()),
            ..Default::default()
        }
    }
    fn execute(&mut self, act: Op) -> Response {
        match act {
            Op::Role | Op::Reset | Op::Scene(_) | Op::Seed(_) => {
                self.director = director::Director::default();
            }
            Op::Tab(_) | Op::Panel | Op::Camera | Op::Track | Op::Zoom(_) => {
                self.director.drag.cancel();
                self.director.placing = None;
            }
            _ => {}
        }
        match act {
            Op::Tab(i) => {
                self.tray.tab = i;
                self.tray.hidden = false;
                Ok(String::new())
            }
            Op::Panel => {
                self.tray.hidden = !self.tray.hidden;
                Ok(String::new())
            }
            Op::Skin => {
                if !self.textures.cycle_mob_pack(false) {
                    return Err("Набор недоступен");
                }
                Ok(format!("Спрайты v{}", self.textures.mob_pack_version()))
            }
            Op::ToggleSfx => {
                self.audio.is_muted = !self.audio.is_muted;
                Ok(if self.audio.is_muted {
                    "Эффекты выключены"
                } else {
                    "Эффекты включены"
                }
                .into())
            }
            Op::Sound(d) => {
                lab::shift(&mut self.tray.sound, d, SOUNDS.len());
                Ok(format!("SFX {}/{}: {:?} · Shift ±10", self.tray.sound + 1, SOUNDS.len(), SOUNDS[self.tray.sound]))
            }
            Op::Play => {
                if self.audio.is_muted {
                    return Err("Сначала включите SFX");
                }
                if self
                    .audio
                    .process_events(std::iter::once(SOUNDS[self.tray.sound]))
                    == 0
                {
                    return Err("Звук недоступен или на откате");
                }
                Ok(format!("SFX {}/{}: {:?} · Shift ±10", self.tray.sound + 1, SOUNDS.len(), SOUNDS[self.tray.sound]))
            }
            Op::Log(d) => {
                self.lab.scroll = self
                    .lab
                    .scroll
                    .saturating_add_signed(d as isize)
                    .min(self.lab.log.len().saturating_sub(14));
                Ok(String::new())
            }
            _ => self.lab.run(act),
        }
    }
    fn pad(&mut self, pad: &Pad, dt: f32) -> Option<Op> {
        let mut action = match pad.key {
            Some(KeyCode::LeftShift | KeyCode::RightShift) if !self.lab.player() => None,
            Some(KeyCode::R) if self.lab.player() => Some(Op::Reset),
            Some(KeyCode::Tab) if self.lab.player() => Some(Op::Tab((self.tray.tab + 1) % 8)),
            _ => pad.key.and_then(|k| hotkey(k, self.tray.tab)),
        };
        let lab = &mut self.lab;
        if pad.pan != Vec2::ZERO {
            if lab.follow {
                lab.cam = lab.tracked();
            }
            lab.follow = false;
            lab.cam = (lab.cam + pad.pan * dt * 850. / lab.zoom)
                .clamp(Vec2::ZERO, vec2(MAP_WIDTH, MAP_HEIGHT));
        }
        if !self.tray.area().contains(pad.cursor) {
            if pad.click {
                action = self
                    .tray
                    .buttons
                    .iter()
                    .find(|(_, r)| r.contains(pad.cursor))
                    .map(|(op, _)| *op);
            } else if pad.wheel != 0
                && !self.tray.hidden
                && self.tray.tab == 7
                && pad.cursor.x < panel::width()
            {
                action = Some(Op::Log(-3 * pad.wheel));
            }
        }
        match action {
            Some(Op::Sound(step)) if pad.shift => Some(Op::Sound(step * 10)),
            other => other,
        }
    }
    fn frame(&mut self, pad: Pad, dt: f32) -> Option<Op> {
        let modal = self.director.modal;
        let changed = self.tray.drawn_size != vec2(screen_width(), screen_height());
        let blocked = modal.is_some() || changed;
        if blocked {
            self.director.drag.cancel();
        }
        let action = if blocked { None } else { self.pad(&pad, dt) };
        let mut manual = 0;
        if let Some(Op::Step(n)) = action {
            manual = n;
            self.lab.paused = true;
            self.lab.clock.reset();
        } else if let Some(op) = action {
            match self.execute(op) {
                Ok(msg) if !msg.is_empty() => self.lab.note(true, &msg),
                Err(msg) => self.lab.note(false, msg),
                _ => {}
            }
        }
        let camera = self.camera();
        let lab = &mut self.lab;
        Probe::push(&mut lab.probe.frames, dt * 1000.);
        let aim = if !self.tray.area().contains(pad.cursor) {
            lab.mark
        } else {
            camera.screen_to_world(pad.cursor)
        };
        let n = if modal.is_some() {
            0
        } else if lab.paused {
            manual
        } else {
            lab.clock.advance_frame(dt * lab::SPEEDS[lab.rate])
        };
        let old = lab.world.simulation_tick;
        let stamp = audio::HitStamp::primary(lab.world.bosses.row(0));
        self.audio.process_events(lab.fx.drain_audio_events());
        for _ in 0..n {
            if !lab.step(pad.movement, aim - lab.world.bosses.boss_pos[0]) {
                break;
            }
            self.audio.process_events(lab.fx.drain_audio_events());
        }
        if audio::HitStamp::primary(lab.world.bosses.row(0)).struck_since(stamp) {
            self.audio.handle_event(AudioEvent::BossHit);
        }
        if manual > 0 {
            let done = lab.world.simulation_tick - old;
            lab.note(done == n, &format!("Шаги: {done} / {n} · мир на паузе"));
        }
        let camera = self.camera();
        let lab = &mut self.lab;
        clear_background(BLACK);
        set_camera(&camera);
        let frame = lab.fx.authority_frame(&lab.world);
        lab.walks.present(
            frame.state.bosses,
            Some(if lab.paused {
                1.
            } else {
                lab.clock.render_fraction()
            }),
            dt,
            !lab.paused || manual > 0,
        );
        render::renderer::render_world_with_walks(
            &frame,
            &self.fonts,
            &self.textures,
            camera.target,
            lab.zoom,
            Some(&lab.walks),
        );
        if !self.tray.hidden && self.director.placing.is_none() {
            let line = 1.6 / lab.zoom;
            draw_circle_lines(
                lab.mark.x,
                lab.mark.y,
                11. / lab.zoom,
                line,
                color_u8!(250, 192, 108, 222),
            );
            draw_circle(lab.mark.x, lab.mark.y, line, GOLD);
        }
        let player = lab.player();
        let area = self.tray.area();
        let center = if lab.follow { lab.tracked() } else { lab.cam };
        set_default_camera();
        crate::render::ui::draw_floaters(&frame, &self.fonts, camera.target, lab.zoom, player);
        let (ui, denied) = if player {
            (crate::render::ui::UiInteraction::default(), None)
        } else {
            self.director.hud.embedded(
                &frame,
                &GameClock::from_world(&lab.world),
                &self.fonts,
                center,
                lab.zoom,
                &self.textures,
                self.audio.is_muted,
                area,
                pad.cursor,
                pad.click,
                pad.spawn,
                pad.shift,
                blocked || action.is_some(),
            )
        };
        if !ui.is_mouse_over_ui && self.director.placing.is_some() {
            set_camera(&camera);
            self.preview(pad.cursor, &camera);
            set_default_camera();
        }
        if !blocked && action.is_none() {
            self.route_game(&pad, &camera, ui, denied);
        } else {
            self.director.drag.cancel();
        }
        self.tray.draw(
            &self.fonts,
            &self.lab,
            self.textures.mob_pack_version(),
            self.audio.is_muted,
            pad.cursor,
            self.director.placing,
        );
        if let Some(modal) = modal {
            self.draw_modal(modal, pad.key == Some(KeyCode::Escape));
        }
        action
    }
}
async fn run(smoke: bool) {
    let fonts = GameFonts::load();
    let textures = GameTextures::load().await;
    let mut audio = AudioManager::load_sfx(Vec::new()).await;
    audio.is_muted = smoke;
    let mut lab = Lab::new();
    lab.run(Op::Role).expect("director start");
    lab.note(true, "Пробел: старт   ·   F1: инструменты   ·   F5: сброс");
    let mut room = Room {
        lab,
        tray: panel::Tray {
            hidden: true,
            ..Default::default()
        },
        director: Default::default(),
        fonts,
        textures,
        audio,
    };
    if smoke {
        smoke::run(&mut room).await;
        return;
    }
    loop {
        let pad = Pad::poll();
        if pad.key == Some(KeyCode::Escape)
            && room.director.modal.is_none()
            && room.director.placing.is_none()
        {
            break;
        }
        room.frame(pad, get_frame_time());
        next_frame().await;
    }
}
