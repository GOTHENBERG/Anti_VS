//! Offline adapter. No PlayScene, transports, policy loading or profile/settings IO.
use super::*;
use crate::camera_input::CameraDrag;
use crate::render::{
    codex::CodexResult,
    item_dossier::{ItemInspectionTarget, draw_item_inspection_modal},
    ui::{DirectorHudCache, UiInteraction, director_minimap_rect},
};

pub(super) const SLOTS: [KeyCode; 8] = [
    KeyCode::Q,
    KeyCode::W,
    KeyCode::E,
    KeyCode::R,
    KeyCode::A,
    KeyCode::S,
    KeyCode::D,
    KeyCode::F,
];

#[derive(Clone, Copy)]
pub(super) enum Modal {
    Codex,
    Mob(u8, bool),
    Item(ItemInspectionTarget, bool),
}

#[derive(Default)]
pub(super) struct Director {
    pub hud: DirectorHudCache,
    pub drag: CameraDrag,
    pub placing: Option<u8>, // 0 = wall; 1..=16 = tier altar
    pub modal: Option<Modal>,
    codex_tab: usize,
}

pub(super) fn map(area: Rect) -> Rect {
    let m = director_minimap_rect(vec2(area.w, area.h));
    Rect::new(area.x + m.x, area.y + m.y, m.w, m.h)
}

impl Lab {
    pub fn card(&mut self, tier: u8, max: bool) -> Response {
        if self.player() || tick::match_finished(&self.world) {
            return Err("Карты недоступны");
        }
        self.squad(tier, max)
    }

    fn available(&self, tier: u8) -> Result<(), &'static str> {
        if self.player() || tick::match_finished(&self.world) {
            return Err("Стройка недоступна");
        }
        let d = self.world.directors.row(0);
        let (cost, cd) = match tier {
            0 => (WALL_COST, d.wall_cooldown),
            1..=16 => {
                if d.total_points_spent < get_squad_config(tier).unlock_spent_threshold {
                    return Err("Тир ещё закрыт");
                }
                (altar_cost(tier), d.altar_cooldown_for_tier(tier))
            }
            _ => return Err("У героя нет алтаря"),
        };
        if cd > 0. {
            return Err("Постройка на откате");
        }
        if d.points < cost {
            return Err("Не хватает душ на стройку");
        }
        Ok(())
    }

    pub fn change_page(&mut self, page: u8) -> Response {
        if self.player() || page > 2 {
            return Err("Страница недоступна");
        }
        let director_id = self.world.directors.row(0).id;
        self.command(Command::SetMobPage { director_id, page });
        Ok(["Орда · T01–08", "Легион · T09–16", "Герои · T17–18"][page as usize].into())
    }

    pub fn place(&mut self, tier: u8, pos: Vec2) -> Response {
        self.available(tier)?;
        let (snapped, valid) = self.preview(tier, pos);
        if !valid {
            return Err("Здесь нельзя строить · ПКМ отменить");
        }
        self.build_at(tier == 0, true, tier, snapped)
    }
    fn preview(&self, tier: u8, pos: Vec2) -> (Vec2, bool) {
        if tier == 0 {
            let p = snap_to_build_grid(pos);
            (p, can_place_wall(&self.world, p))
        } else {
            let p = snap_altar_to_grid(pos);
            (p, can_place_blood_altar(&self.world, p))
        }
    }
}
impl Room {
    pub(super) fn result(&mut self, result: Response) {
        match result {
            Ok(msg) if !msg.is_empty() => self.lab.note(true, &msg),
            Err(msg) => self.lab.note(false, msg),
            _ => {}
        }
    }
    fn select_build(&mut self, tier: u8) -> Response {
        self.lab.available(tier)?;
        self.director.placing = Some(tier);
        self.director.drag.cancel();
        Ok(if tier == 0 {
            "Стена".into()
        } else {
            format!("T{tier:02} · алтарь · {:.0} душ", altar_cost(tier))
        })
    }
    pub(super) fn preview(&self, mouse: Vec2, camera: &Camera2D) {
        if let Some(tier) = self.director.placing
            && self.tray.area().contains(mouse)
        {
            let (p, valid) = self.lab.preview(tier, camera.screen_to_world(mouse));
            let valid = valid && self.lab.available(tier).is_ok();
            let size = if tier == 0 { 50. } else { 100. };
            let c = if valid {
                Color::from_hex(0x91e3be)
            } else {
                Color::from_hex(0xf27768)
            };
            draw_rectangle(
                p.x - size * 0.5,
                p.y - size * 0.5,
                size,
                size,
                Color { a: 0.24, ..c },
            );
            draw_rectangle_lines(p.x - size * 0.5, p.y - size * 0.5, size, size, 3., c);
            draw_circle(p.x, p.y, 3., c);
        }
    }
    pub(super) fn draw_modal(&mut self, modal: Modal, escape: bool) {
        let frame = self.lab.fx.authority_frame(&self.lab.world);
        let mut buy = None;
        self.director.modal = match modal {
            Modal::Codex => {
                if escape {
                    None
                } else {
                    match draw_codex(&mut self.director.codex_tab, &self.fonts, &self.textures) {
                        Some(CodexResult::MobDossier(t)) => Some(Modal::Mob(t, true)),
                        Some(CodexResult::ItemInspection(i)) => Some(Modal::Item(i, true)),
                        Some(CodexResult::Close) => None,
                        None => Some(modal),
                    }
                }
            }
            Modal::Mob(t, back) => {
                let m = draw_mob_dossier(t, &frame.state, &self.fonts, &self.textures);
                if m.summon_requested && !escape {
                    buy = Some(t);
                }
                if m.close_requested || escape {
                    back.then_some(Modal::Codex)
                } else {
                    Some(modal)
                }
            }
            Modal::Item(i, back) => {
                if draw_item_inspection_modal(i, &frame.state, &self.fonts, &self.textures)
                    || escape
                {
                    back.then_some(Modal::Codex)
                } else {
                    Some(modal)
                }
            }
        };
        if self.director.modal.is_none() {
            self.audio.handle_event(AudioEvent::BookClose);
        }
        if let Some(t) = buy {
            let result = self.lab.card(t, false);
            self.result(result);
        }
    }
    fn open_modal(&mut self, modal: Modal) {
        self.director.drag.cancel();
        self.director.placing = None;
        self.director.modal = Some(modal);
        self.audio.handle_event(AudioEvent::BookOpen);
    }
    fn director_key(&mut self, pad: &Pad) -> Option<Response> {
        let k = pad.key?;
        let page = self.lab.world.directors.row(0).mob_page;
        if let Some(i) = SLOTS.iter().position(|&v| v == k) {
            let tier = page * 8 + i as u8 + 1;
            return Some(if pad.ctrl {
                self.select_build(tier)
            } else {
                self.lab.card(tier, pad.shift)
            });
        }
        Some(match k {
            KeyCode::Tab => self.lab.change_page((page + 1) % 3),
            KeyCode::Key1 => self.lab.change_page(0),
            KeyCode::Key2 => self.lab.change_page(1),
            KeyCode::Key3 => self.lab.change_page(2),
            KeyCode::B => self.select_build(0),
            KeyCode::I => {
                self.open_modal(Modal::Codex);
                Ok(String::new())
            }
            KeyCode::Z | KeyCode::X | KeyCode::C
                if !pad.ctrl && !tick::match_finished(&self.lab.world) =>
            {
                self.lab.run(Op::Grade(
                    if k == KeyCode::Z {
                        0
                    } else if k == KeyCode::X {
                        1
                    } else {
                        2
                    },
                    pad.shift,
                ))
            }
            _ => return None,
        })
    }
    fn hud_action(&mut self, ui: UiInteraction) -> Response {
        if ui.clicked_pause {
            return self.execute(Op::Pause);
        }
        if ui.clicked_sound_toggle {
            return self.execute(Op::ToggleSfx);
        }
        if ui.clicked_codex {
            self.open_modal(Modal::Codex);
        }
        if let Some(t) = ui.open_dossier_tier {
            self.open_modal(Modal::Mob(t, false));
        }
        if let Some(i) = ui.open_item_inspection {
            self.open_modal(Modal::Item(i, false));
        }
        if let Some(p) = ui.set_mob_page {
            return self.lab.change_page(p);
        }
        if tick::match_finished(&self.lab.world) {
            return Err("Матч окончен · F5: сброс");
        }
        if let Some(t) = ui.direct_summon_tier {
            return self.lab.card(t, false);
        }
        if let Some(t) = ui.direct_summon_max_tier {
            return self.lab.card(t, true);
        }
        if let Some(g) = ui.upgrade_grade {
            return self.lab.run(Op::Grade(g, false));
        }
        if let Some(g) = ui.upgrade_grade_max {
            return self.lab.run(Op::Grade(g, true));
        }
        if ui.start_wall_placement {
            return self.select_build(0);
        }
        if let Some(t) = ui.altar_tier
            && ui.start_altar_placement
        {
            return self.select_build(t);
        }
        Ok(String::new())
    }
    pub(super) fn route_game(
        &mut self,
        pad: &Pad,
        camera: &Camera2D,
        ui: UiInteraction,
        denied: Option<&'static str>,
    ) {
        let area = self.tray.area();
        let over_hud = ui.is_mouse_over_ui;
        let director = !self.lab.player();
        if self.director.placing.is_some() && (pad.spawn || pad.key == Some(KeyCode::Escape)) {
            self.director.placing = None;
            self.director.drag.cancel();
            self.lab.note(true, "Стройка отменена");
            return;
        }
        if director {
            let map = map(area);
            let pan = !over_hud
                && area.contains(pad.cursor)
                && !pad.alt
                && self.director.placing.is_none();
            let center = if self.lab.follow {
                self.lab.tracked()
            } else {
                self.lab.cam
            };
            if let Some(target) =
                self.director
                    .drag
                    .update(pad.pointer, Some(map), pan, center, self.lab.zoom)
            {
                self.lab.follow = false;
                self.lab.cam = target;
            }
            if let Some(msg) = denied {
                self.lab.note(false, msg);
                return;
            }
            if (pad.click || pad.spawn) && over_hud {
                let result = self.hud_action(ui);
                self.result(result);
                return;
            }
            if let Some(result) = self.director_key(pad) {
                self.result(result);
                return;
            }
        }
        if !area.contains(pad.cursor) || over_hud {
            return;
        }
        if pad.wheel != 0 {
            let result = self.lab.run(Op::Zoom(pad.wheel));
            self.result(result);
            return;
        }
        if !(pad.click || pad.spawn) {
            return;
        }
        let world = camera.screen_to_world(pad.cursor);
        if let Some(tier) = self.director.placing {
            if pad.click {
                let result = self.lab.place(tier, world);
                if result.is_ok() {
                    self.director.placing = None;
                }
                self.result(result);
            }
        } else if !self.tray.hidden && pad.alt {
            let mark = world.clamp(
                Vec2::splat(35.),
                vec2(MAP_WIDTH, MAP_HEIGHT) - Vec2::splat(35.),
            );
            self.lab.mark = mark;
            if pad.spawn {
                let result = self.lab.run(Op::Spawn);
                self.result(result);
            } else {
                self.lab
                    .note(true, &format!("Метка: {:.0}, {:.0}", mark.x, mark.y));
            }
        }
    }
}
