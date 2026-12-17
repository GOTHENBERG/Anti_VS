use macroquad::prelude::*;
use serde::{Deserialize, Serialize};
use crate::render::font::GameFonts;

mod config;
mod packs;
mod theatre;
use crate::render::textures::GameTextures;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameRole {
    Director,
    Boss,
}

#[derive(Clone, Debug)]
pub enum MenuAction {
    Local(GameRole),
    Host { bind_address: String, rules: crate::core::time::MatchRules },
    Join { address: String },
    HostIroh { role: GameRole, rules: crate::core::time::MatchRules },
    JoinIroh { invite: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ConnectionMode {
    Internet,
    Lan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NetworkField {
    HostBind,
    MatchMinutes,
    HostAddress,
    Invite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BossControlScheme {
    DirectKeyboard, // 1) только wasd и пробел
    MouseRts,       // 2) движение на ПКМ, 'S' стоп, Shift - очереди приказов
}

impl BossControlScheme {
    pub fn name_ru(&self) -> &'static str {
        match self {
            BossControlScheme::DirectKeyboard => "Только WASD + Пробел",
            BossControlScheme::MouseRts => "ПКМ (RTS) + 'S' Стоп",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerControl {
    Up,
    Down,
    Left,
    Right,
    Dash,
    Stop,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerSettings {
    pub nickname: String,
    pub skin: u8,
    /// Zero follows the newest available mob artwork; positive versions are pinned.
    pub mob_pack: u8,
    pub control_scheme: BossControlScheme,
    pub move_up: String,
    pub move_down: String,
    pub move_left: String,
    pub move_right: String,
    pub dash: String,
    pub stop: String,
}

impl Default for PlayerSettings {
    fn default() -> Self {
        Self {
            nickname: "Игрок".to_string(),
            skin: 0,
            mob_pack: 0,
            control_scheme: BossControlScheme::DirectKeyboard,
            move_up: "W".to_string(),
            move_down: "S".to_string(),
            move_left: "A".to_string(),
            move_right: "D".to_string(),
            dash: "Space".to_string(),
            stop: "S".to_string(),
        }
    }
}

impl PlayerSettings {
    pub fn key_for(&self, control: PlayerControl) -> KeyCode {
        let name = match control {
            PlayerControl::Up => &self.move_up,
            PlayerControl::Down => &self.move_down,
            PlayerControl::Left => &self.move_left,
            PlayerControl::Right => &self.move_right,
            PlayerControl::Dash => &self.dash,
            PlayerControl::Stop => &self.stop,
        };
        parse_key_code(name).unwrap_or(match control {
            PlayerControl::Up => KeyCode::W,
            PlayerControl::Down => KeyCode::S,
            PlayerControl::Left => KeyCode::A,
            PlayerControl::Right => KeyCode::D,
            PlayerControl::Dash => KeyCode::Space,
            PlayerControl::Stop => KeyCode::S,
        })
    }

    fn set_key(&mut self, control: PlayerControl, key: KeyCode) {
        let name = format!("{:?}", key);
        match control {
            PlayerControl::Up => self.move_up = name,
            PlayerControl::Down => self.move_down = name,
            PlayerControl::Left => self.move_left = name,
            PlayerControl::Right => self.move_right = name,
            PlayerControl::Dash => self.dash = name,
            PlayerControl::Stop => self.stop = name,
        }
    }

    fn key_name(&self, control: PlayerControl) -> &str {
        match control {
            PlayerControl::Up => &self.move_up,
            PlayerControl::Down => &self.move_down,
            PlayerControl::Left => &self.move_left,
            PlayerControl::Right => &self.move_right,
            PlayerControl::Dash => &self.dash,
            PlayerControl::Stop => &self.stop,
        }
    }
}

pub struct MainMenu {
    pub settings: PlayerSettings,
    editing_nickname: bool,
    show_controls: bool,
    rebinding: Option<PlayerControl>,
    show_multiplayer: bool,
    connection_mode: ConnectionMode,
    network_field: Option<NetworkField>,
    host_bind_address: String,
    host_match_minutes: String,
    host_address: String,
    invite: String,
    iroh_host_role: GameRole,
    notice: Option<String>,
    settings_notice: Option<String>,
}

impl MainMenu {
    pub fn load() -> Self {
        let (settings, settings_notice) = config::load(std::path::Path::new(config::PATH));
        Self {
            settings,
            editing_nickname: false,
            show_controls: false,
            rebinding: None,
            show_multiplayer: false,
            connection_mode: ConnectionMode::Internet,
            network_field: None,
            host_bind_address: "0.0.0.0:45678".to_string(),
            host_match_minutes: "17".to_string(),
            host_address: "26.0.0.1:45678".to_string(),
            invite: String::new(),
            iroh_host_role: GameRole::Director,
            notice: None,
            settings_notice,
        }
    }

    fn save_settings(&mut self) {
        self.settings_notice = config::save(std::path::Path::new(config::PATH), &self.settings)
            .err()
            .map(|error| {
                eprintln!("Не удалось сохранить настройки. {error}");
                config::save_warning(&error).to_owned()
            });
    }

    pub fn toggle_control_scheme(&mut self) {
        self.settings.control_scheme = match self.settings.control_scheme {
            BossControlScheme::DirectKeyboard => BossControlScheme::MouseRts,
            BossControlScheme::MouseRts => BossControlScheme::DirectKeyboard,
        };
        self.save_settings();
    }

    pub fn draw_settings_notice(&self, fonts: &GameFonts) {
        let Some(notice) = &self.settings_notice else { return };
        let width = 620.0f32.min(screen_width() - 20.0);
        let lines = fonts.wrap_text(notice, 12.0, width - 24.0);
        let height = 12.0 + lines.len() as f32 * 17.0;
        let x = (screen_width() - width) * 0.5;
        let y = screen_height() - height - 12.0;
        let amber = Color::new(1.0, 0.72, 0.38, 1.0);
        draw_rectangle(x, y, width, height, Color::new(0.10, 0.06, 0.07, 0.98));
        draw_rectangle_lines(x, y, width, height, 1.4, amber);
        for (index, line) in lines.iter().enumerate() {
            fonts.draw_text(line, x + 12.0, y + 18.0 + index as f32 * 17.0, 12.0, amber);
        }
    }

    pub fn set_notice(&mut self, notice: String) {
        self.notice = Some(notice);
    }

    /// A committed navigation action, not hover, free typing or an empty click.
    pub(crate) fn draw_with_audio(
        &mut self, fonts: &GameFonts, textures: &mut GameTextures, audio: &crate::audio::AudioManager,
    ) -> Option<MenuAction> {
        let selection = |m: &Self| (
            m.show_controls, m.show_multiplayer, m.rebinding, m.connection_mode,
            m.iroh_host_role, m.settings.skin, m.settings.mob_pack, m.settings.control_scheme,
        );
        let before = selection(self);
        let action = self.draw(fonts, textures);
        if action.is_some() || selection(self) != before {
            audio.handle_event(crate::audio::AudioEvent::UiClick);
        }
        action
    }

    pub fn draw(&mut self, fonts: &GameFonts, textures: &mut GameTextures) -> Option<MenuAction> {
        if self.show_multiplayer {
            let action = self.draw_multiplayer(fonts, textures);
            self.draw_settings_notice(fonts);
            return action;
        }
        let w = screen_width();
        let h = screen_height();
        let (mx, my) = mouse_position();
        let panel_w = 650.0f32.min(w - 40.0);
        let panel_h = 650.0f32.min(h - 36.0);
        let x = (w - panel_w) * 0.5;
        let y = (h - panel_h) * 0.5;
        theatre::backdrop(Rect::new(x, y, panel_w, panel_h), textures, self.settings.skin);

        let title = "REVERSE SURVIVOR";
        let title_w = fonts.measure_heading(title, 34.0).width;
        fonts.draw_heading(title, (w - title_w) * 0.5, y + 64.0, 34.0, Color::new(0.96, 0.78, 0.38, 1.0));
        let subtitle = "THE DIRECTOR  •  АРЕНА, КОТОРАЯ УЧИТСЯ";
        let subtitle_w = fonts.measure_heading(subtitle, 12.0).width;
        fonts.draw_heading(subtitle, (w - subtitle_w) * 0.5, y + 91.0, 12.0, Color::new(0.72, 0.72, 0.82, 0.95));

        let name_rect = Rect::new(x + 42.0, y + 116.0, panel_w - 84.0, 48.0);
        let name_hover = contains(name_rect, mx, my);
        draw_rectangle(name_rect.x, name_rect.y, name_rect.w, name_rect.h, Color::new(0.025, 0.03, 0.055, 1.0));
        draw_rectangle_lines(name_rect.x, name_rect.y, name_rect.w, name_rect.h, 1.3, if self.editing_nickname || name_hover { GOLD } else { GRAY });
        fonts.draw_heading("НИКНЕЙМ", name_rect.x + 12.0, name_rect.y - 4.0, 10.0, Color::new(0.72, 0.72, 0.82, 1.0));
        let cursor = if self.editing_nickname && (get_time() as u64 % 2 == 0) { "|" } else { "" };
        let name_text = format!("{}{}", self.settings.nickname, cursor);
        fonts.draw_heading(&name_text, name_rect.x + 14.0, name_rect.y + 31.0, 18.0, WHITE);
        if is_mouse_button_pressed(MouseButton::Left) && name_hover {
            self.editing_nickname = true;
            self.show_controls = false;
        } else if is_mouse_button_pressed(MouseButton::Left) && !name_hover {
            self.editing_nickname = false;
        }
        if self.editing_nickname {
            let mut changed = false;
            while let Some(ch) = get_char_pressed() {
                if !ch.is_control() && self.settings.nickname.chars().count() < 32 {
                    self.settings.nickname.push(ch);
                    changed = true;
                }
            }
            if is_key_pressed(KeyCode::Backspace) {
                self.settings.nickname.pop();
                changed = true;
            }
            if is_key_pressed(KeyCode::Enter) {
                self.editing_nickname = false;
            }
            if changed {
                self.save_settings();
            }
        }

        let skin_y = name_rect.y + 67.0;
        fonts.draw_heading("ОБРАЗ БОССА", x + 46.0, skin_y + 17.0, 12.0, LIGHTGRAY);
        let skin_names = ["Алый рыцарь", "Ледяной страж", "Лесной дух", "Сумрачный", "Золотой"];
        let skin_tints = skin_palette();
        let left = Rect::new(x + panel_w - 238.0, skin_y - 3.0, 38.0, 34.0);
        let right = Rect::new(x + panel_w - 54.0, skin_y - 3.0, 38.0, 34.0);
        let skin_box = Rect::new(x + panel_w - 194.0, skin_y - 3.0, 132.0, 34.0);
        draw_menu_button(left, "‹", contains(left, mx, my), fonts);
        draw_menu_button(right, "›", contains(right, mx, my), fonts);
        draw_rectangle(skin_box.x, skin_box.y, skin_box.w, skin_box.h, Color::new(0.025, 0.03, 0.055, 1.0));
        draw_rectangle_lines(skin_box.x, skin_box.y, skin_box.w, skin_box.h, 1.0, skin_tints[self.settings.skin as usize]);
        draw_circle(skin_box.x + 14.0, skin_box.y + 17.0, 7.0, skin_tints[self.settings.skin as usize]);
        let skin_name = skin_names[self.settings.skin as usize];
        let skin_text_w = fonts.measure_heading(skin_name, 10.0).width;
        fonts.draw_heading(skin_name, skin_box.x + 26.0 + ((skin_box.w - 30.0 - skin_text_w) * 0.5).max(0.0), skin_box.y + 21.0, 10.0, WHITE);
        if is_mouse_button_pressed(MouseButton::Left) && contains(left, mx, my) {
            self.settings.skin = (self.settings.skin + 4) % 5;
            self.save_settings();
        }
        if is_mouse_button_pressed(MouseButton::Left) && contains(right, mx, my) {
            self.settings.skin = (self.settings.skin + 1) % 5;
            self.save_settings();
        }

        let controls_rect = Rect::new(x + 42.0, skin_y + 48.0, panel_w - 84.0, 38.0);
        draw_menu_button(controls_rect, if self.show_controls { "УПРАВЛЕНИЕ  ▴" } else { "УПРАВЛЕНИЕ  ▾" }, contains(controls_rect, mx, my), fonts);
        if is_mouse_button_pressed(MouseButton::Left) && contains(controls_rect, mx, my) {
            self.show_controls = !self.show_controls;
            self.rebinding = None;
            self.editing_nickname = false;
        }

        let mut button_y = controls_rect.y + 56.0;
        if !self.show_controls {
            let height = if panel_h >= 570.0 { 66.0 } else { 40.0 };
            self.draw_mob_packs(fonts, textures, Rect::new(x + 42.0, button_y, panel_w - 84.0, height));
            button_y += height + 16.0;
        }
        if self.show_controls {
            let mode_rect = Rect::new(x + 42.0, button_y, panel_w - 84.0, 32.0);
            let mode_text = format!("РЕЖИМ: {}  ⟲", self.settings.control_scheme.name_ru());
            draw_menu_button(mode_rect, &mode_text, contains(mode_rect, mx, my), fonts);
            if is_mouse_button_pressed(MouseButton::Left) && contains(mode_rect, mx, my) {
                self.toggle_control_scheme();
            }
            button_y += 38.0;

            let controls: &[(PlayerControl, &str)] = match self.settings.control_scheme {
                BossControlScheme::DirectKeyboard => &[
                    (PlayerControl::Up, "Движение вверх"),
                    (PlayerControl::Down, "Движение вниз"),
                    (PlayerControl::Left, "Движение влево"),
                    (PlayerControl::Right, "Движение вправо"),
                    (PlayerControl::Dash, "Рывок"),
                ],
                BossControlScheme::MouseRts => {
                    let rts_info_row = Rect::new(x + 42.0, button_y, panel_w - 84.0, 30.0);
                    draw_rectangle(rts_info_row.x, rts_info_row.y, rts_info_row.w, rts_info_row.h, Color::new(0.035, 0.04, 0.07, 1.0));
                    draw_rectangle_lines(rts_info_row.x, rts_info_row.y, rts_info_row.w, rts_info_row.h, 0.8, Color::new(0.25, 0.28, 0.36, 1.0));
                    fonts.draw_text("Движение (клик / Shift-очередь)", rts_info_row.x + 12.0, rts_info_row.y + 20.0, 12.0, LIGHTGRAY);
                    let rts_kw = fonts.measure_heading("ПКМ", 11.0).width;
                    fonts.draw_heading("ПКМ", rts_info_row.x + rts_info_row.w - rts_kw - 12.0, rts_info_row.y + 20.0, 11.0, GOLD);
                    button_y += 34.0;

                    &[
                        (PlayerControl::Stop, "Остановиться (Стоп)"),
                        (PlayerControl::Dash, "Рывок"),
                    ]
                }
            };
            for &(control, label) in controls {
                let row = Rect::new(x + 42.0, button_y, panel_w - 84.0, 30.0);
                let active = self.rebinding == Some(control);
                draw_rectangle(row.x, row.y, row.w, row.h, Color::new(0.035, 0.04, 0.07, 1.0));
                draw_rectangle_lines(row.x, row.y, row.w, row.h, 0.8, if active { GOLD } else { Color::new(0.25, 0.28, 0.36, 1.0) });
                fonts.draw_text(label, row.x + 12.0, row.y + 20.0, 12.0, LIGHTGRAY);
                let key_label = if active { "нажмите клавишу…" } else { self.settings.key_name(control) };
                let kw = fonts.measure_heading(key_label, 11.0).width;
                fonts.draw_heading(key_label, row.x + row.w - kw - 12.0, row.y + 20.0, 11.0, if active { GOLD } else { WHITE });
                if is_mouse_button_pressed(MouseButton::Left) && contains(row, mx, my) {
                    self.rebinding = Some(control);
                }
                button_y += 34.0;
            }
            if let Some(control) = self.rebinding {
                if let Some(key) = get_last_key_pressed() {
                    if key != KeyCode::Escape && key != KeyCode::Enter {
                        if parse_key_code(&format!("{:?}", key)).is_some() {
                            self.settings.set_key(control, key);
                            self.save_settings();
                            self.rebinding = None;
                        }
                    } else if key == KeyCode::Escape {
                        self.rebinding = None;
                    }
                }
            }
            button_y += 4.0;
        }

        let director_rect = Rect::new(x + 42.0, button_y, panel_w - 84.0, 54.0);
        let boss_rect = Rect::new(x + 42.0, button_y + 65.0, panel_w - 84.0, 54.0);
        let multiplayer_rect = Rect::new(x + 42.0, button_y + 130.0, panel_w - 84.0, 48.0);
        theatre::choice(director_rect, theatre::Seal::Eye, "ИГРАТЬ ЗА ДИРЕКТОРА  ·  ПРОТИВ БОССА ИИ", contains(director_rect, mx, my), fonts);
        theatre::choice(boss_rect, theatre::Seal::Sun, "ИГРАТЬ ЗА БОССА  ·  ПРОТИВ ДИРЕКТОРА ИИ", contains(boss_rect, mx, my), fonts);
        theatre::choice(multiplayer_rect, theatre::Seal::Link, "СЕТЕВАЯ ИГРА  ·  СОЗДАТЬ / ПОДКЛЮЧИТЬСЯ", contains(multiplayer_rect, mx, my), fonts);
        if !self.show_controls && self.settings_notice.is_none() {
            fonts.draw_text("Директор и босс используют сохранённые обученные модели.", x + 44.0, y + panel_h - 14.0, 10.5, Color::new(0.62, 0.64, 0.72, 0.9));
        }
        self.draw_settings_notice(fonts);
        if is_mouse_button_pressed(MouseButton::Left) && contains(director_rect, mx, my) {
            if self.settings.nickname.trim().is_empty() {
                self.settings.nickname = "Игрок".to_string();
                self.save_settings();
            }
            return Some(MenuAction::Local(GameRole::Director));
        }
        if is_mouse_button_pressed(MouseButton::Left) && contains(boss_rect, mx, my) {
            if self.settings.nickname.trim().is_empty() {
                self.settings.nickname = "Игрок".to_string();
                self.save_settings();
            }
            return Some(MenuAction::Local(GameRole::Boss));
        }
        if is_mouse_button_pressed(MouseButton::Left) && contains(multiplayer_rect, mx, my) {
            self.show_multiplayer = true;
            self.notice = None;
            self.network_field = None;
        }
        None
    }


    fn draw_multiplayer(&mut self, fonts: &GameFonts, textures: &GameTextures) -> Option<MenuAction> {
        let w = screen_width();
        let h = screen_height();
        let (mx, my) = mouse_position();
        let clicked = |rect| is_mouse_button_pressed(MouseButton::Left) && contains(rect, mx, my);
        let panel_w = 650.0f32.min(w - 40.0);
        let panel_h = 600.0f32.min(h - 36.0);
        let x = (w - panel_w) * 0.5;
        let y = (h - panel_h) * 0.5;
        theatre::backdrop(Rect::new(x, y, panel_w, panel_h), textures, self.settings.skin);

        let title = "СЕТЕВАЯ ИГРА";
        let title_w = fonts.measure_heading(title, 29.0).width;
        fonts.draw_heading(title, (w - title_w) * 0.5, y + 48.0, 29.0, GOLD);
        let profile = format!("Игрок: {}  ·  Образ {}", self.settings.nickname, self.settings.skin + 1);
        let field_x = x + 42.0;
        let field_w = panel_w - 84.0;
        fonts.draw_text(&profile, field_x, y + 74.0, 12.0, LIGHTGRAY);
        let half_w = (field_w - 10.0) * 0.5;
        let tab_y = y + 87.0;
        for (index, (mode, label)) in [
            (ConnectionMode::Internet, "ИНТЕРНЕТ (IROH)"),
            (ConnectionMode::Lan, "LAN / VPN"),
        ].into_iter().enumerate() {
            let tab = Rect::new(field_x + index as f32 * (half_w + 10.0), tab_y, half_w, 34.0);
            if clicked(tab) && self.connection_mode != mode {
                self.connection_mode = mode;
                self.network_field = None;
                self.notice = None;
            }
            draw_menu_button(tab, label, contains(tab, mx, my) || self.connection_mode == mode, fonts);
        }

        let internet = self.connection_mode == ConnectionMode::Internet;
        let bind_rect = Rect::new(field_x, y + 150.0, field_w, 36.0);
        let minutes_rect = Rect::new(field_x, if internet { y + 150.0 } else { y + 207.0 }, if internet { half_w } else { field_w }, 36.0);
        let create_rect = Rect::new(field_x, y + 260.0, field_w, 48.0);
        let invite_rect = Rect::new(field_x, y + 373.0, field_w - 117.0, 40.0);
        let paste_rect = Rect::new(field_x + field_w - 107.0, invite_rect.y, 107.0, invite_rect.h);
        let address_rect = Rect::new(field_x, invite_rect.y, field_w, invite_rect.h);
        let join_rect = Rect::new(field_x, y + 429.0, field_w, 48.0);
        let back_rect = Rect::new(field_x, y + panel_h - 61.0, field_w, 39.0);

        if internet {
            let role_x = field_x + half_w + 10.0;
            fonts.draw_heading("РОЛЬ ХОСТА", role_x + 12.0, minutes_rect.y - 5.0, 9.5, LIGHTGRAY);
            let role_w = (half_w - 6.0) * 0.5;
            for (index, (role, label)) in [
                (GameRole::Director, "ДИРЕКТОР"),
                (GameRole::Boss, "БОСС"),
            ].into_iter().enumerate() {
                let rect = Rect::new(role_x + index as f32 * (role_w + 6.0), minutes_rect.y, role_w, minutes_rect.h);
                if clicked(rect) {
                    self.iroh_host_role = role;
                }
                draw_menu_button(rect, label, self.iroh_host_role == role || contains(rect, mx, my), fonts);
            }
            let help = if self.iroh_host_role == GameRole::Boss {
                "Хост и друзья играют за Боссов, Директором управляет ИИ."
            } else {
                "Хост играет за Директора, друзья подключаются за Боссов."
            };
            fonts.draw_text(help, field_x, y + 214.0, 11.0, LIGHTGRAY);

            let paste = clicked(paste_rect);
            if paste {
                self.network_field = Some(NetworkField::Invite);
                paste_invite(&mut self.invite);
            }
            draw_menu_button(paste_rect, "ВСТАВИТЬ", contains(paste_rect, mx, my), fonts);
            draw_menu_input(invite_rect, "ПРИГЛАШЕНИЕ В КОМНАТУ", &self.invite,
                self.network_field == Some(NetworkField::Invite), mx, my, fonts);
            fonts.draw_text("Создайте комнату и передайте приглашение друзьям.", field_x, y + 337.0, 11.0, LIGHTGRAY);
        } else {
            draw_menu_input(bind_rect, "АДРЕС И ПОРТ ПРИВЯЗКИ", &self.host_bind_address,
                self.network_field == Some(NetworkField::HostBind), mx, my, fonts);
            draw_menu_input(address_rect, "АДРЕС И ПОРТ ХОСТА", &self.host_address,
                self.network_field == Some(NetworkField::HostAddress), mx, my, fonts);
            fonts.draw_text("Подключение к Директору по локальной сети или VPN.", field_x, y + 337.0, 11.0, LIGHTGRAY);
        }
        draw_menu_input(minutes_rect, "ТАЙМЕР МАТЧА, МИНУТ (1–180)", &self.host_match_minutes,
            self.network_field == Some(NetworkField::MatchMinutes), mx, my, fonts);
        draw_menu_button(create_rect, "СОЗДАТЬ КОМНАТУ", contains(create_rect, mx, my), fonts);
        draw_menu_button(join_rect, "ПОДКЛЮЧИТЬСЯ ЗА БОССА", contains(join_rect, mx, my), fonts);

        if clicked(minutes_rect) {
            self.network_field = Some(NetworkField::MatchMinutes);
        } else if !internet && clicked(bind_rect) {
            self.network_field = Some(NetworkField::HostBind);
        } else if !internet && clicked(address_rect) {
            self.network_field = Some(NetworkField::HostAddress);
        } else if internet && clicked(invite_rect) {
            self.network_field = Some(NetworkField::Invite);
        }

        if let Some(field) = self.network_field {
            let value = match field {
                NetworkField::HostBind => &mut self.host_bind_address,
                NetworkField::MatchMinutes => &mut self.host_match_minutes,
                NetworkField::HostAddress => &mut self.host_address,
                NetworkField::Invite => &mut self.invite,
            };
            let limit = match field {
                NetworkField::MatchMinutes => 4,
                NetworkField::Invite => MAX_INVITE_BYTES,
                _ => 256,
            };
            let control = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
            let pasted_invite = field == NetworkField::Invite && control && is_key_pressed(KeyCode::V);
            if pasted_invite {
                paste_invite(value);
            }
            while let Some(ch) = get_char_pressed() {
                let allowed = match field {
                    NetworkField::HostBind | NetworkField::HostAddress => ch.is_ascii_alphanumeric() || ".:-[]%".contains(ch),
                    NetworkField::MatchMinutes => ch.is_ascii_digit() || ch == '.',
                    NetworkField::Invite => ch.is_ascii_graphic(),
                };
                if !pasted_invite && allowed && value.len() < limit {
                    value.push(ch);
                }
            }
            if is_key_pressed(KeyCode::Backspace) {
                value.pop();
            }
            if is_key_pressed(KeyCode::Enter) {
                self.network_field = None;
            }
        }

        if clicked(back_rect) || is_key_pressed(KeyCode::Escape) {
            self.show_multiplayer = false;
            self.network_field = None;
            self.notice = None;
            return None;
        }
        if clicked(create_rect) {
            if let Some(rules) = self.host_match_minutes.trim().parse::<f32>().ok()
                .and_then(crate::core::time::MatchRules::from_host_minutes)
            {
                return Some(if internet {
                    MenuAction::HostIroh { role: self.iroh_host_role, rules }
                } else {
                    MenuAction::Host { bind_address: self.host_bind_address.trim().to_string(), rules }
                });
            }
            self.notice = Some("Укажите длительность матча от 1 до 180 минут.".to_string());
        }
        if clicked(join_rect) {
            let address = if internet { self.invite.trim() } else { self.host_address.trim() };
            if address.is_empty() {
                self.notice = Some(if internet { "Вставьте приглашение хоста." } else { "Введите адрес хоста." }.to_string());
            } else {
                return Some(if internet {
                    MenuAction::JoinIroh { invite: address.to_string() }
                } else {
                    MenuAction::Join { address: address.to_string() }
                });
            }
        }
        if let Some(notice) = &self.notice {
            fonts.draw_text(notice, field_x, y + panel_h - 77.0, 11.0, Color::new(1.0, 0.45, 0.35, 1.0));
        }
        draw_menu_button(back_rect, "НАЗАД", contains(back_rect, mx, my), fonts);
        None
    }
}

const MAX_INVITE_BYTES: usize = 8_192;

fn paste_invite(invite: &mut String) {
    if let Some(text) = macroquad::window::miniquad::window::clipboard_get() {
        let text = text.trim();
        if text.len() <= MAX_INVITE_BYTES && text.chars().all(|ch| !ch.is_control()) {
            invite.clear();
            invite.push_str(text);
        }
    }
}

pub fn skin_tint(skin: u8) -> Color {
    skin_palette()[(skin % 5) as usize]
}

fn skin_palette() -> [Color; 5] {
    [
        Color::new(1.0, 1.0, 1.0, 1.0),
        Color::new(0.65, 0.82, 1.0, 1.0),
        Color::new(0.68, 1.0, 0.76, 1.0),
        Color::new(0.82, 0.68, 1.0, 1.0),
        Color::new(1.0, 0.84, 0.50, 1.0),
    ]
}

fn draw_menu_input(
    rect: Rect,
    label: &str,
    value: &str,
    active: bool,
    mx: f32,
    my: f32,
    fonts: &GameFonts,
) {
    let hovered = contains(rect, mx, my);
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, Color::new(0.025, 0.03, 0.055, 1.0));
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.2, if active || hovered { GOLD } else { GRAY });
    fonts.draw_heading(label, rect.x + 12.0, rect.y - 5.0, 9.5, Color::new(0.72, 0.72, 0.82, 1.0));
    let cursor = if active && (get_time() as u64 % 2 == 0) { "|" } else { "" };
    fonts.draw_heading(&format!("{value}{cursor}"), rect.x + 12.0, rect.y + 26.0, 14.0, WHITE);
}

fn parse_key_code(name: &str) -> Option<KeyCode> {
    Some(match name {
        "A" => KeyCode::A, "B" => KeyCode::B, "C" => KeyCode::C, "D" => KeyCode::D,
        "E" => KeyCode::E, "F" => KeyCode::F, "G" => KeyCode::G, "H" => KeyCode::H,
        "I" => KeyCode::I, "J" => KeyCode::J, "K" => KeyCode::K, "L" => KeyCode::L,
        "M" => KeyCode::M, "N" => KeyCode::N, "O" => KeyCode::O, "P" => KeyCode::P,
        "Q" => KeyCode::Q, "R" => KeyCode::R, "S" => KeyCode::S, "T" => KeyCode::T,
        "U" => KeyCode::U, "V" => KeyCode::V, "W" => KeyCode::W, "X" => KeyCode::X,
        "Y" => KeyCode::Y, "Z" => KeyCode::Z,
        "Space" => KeyCode::Space, "Enter" => KeyCode::Enter, "Tab" => KeyCode::Tab,
        "Left" => KeyCode::Left, "Right" => KeyCode::Right, "Up" => KeyCode::Up, "Down" => KeyCode::Down,
        "LeftShift" => KeyCode::LeftShift, "RightShift" => KeyCode::RightShift,
        "LeftControl" => KeyCode::LeftControl, "RightControl" => KeyCode::RightControl,
        "LeftAlt" => KeyCode::LeftAlt, "RightAlt" => KeyCode::RightAlt,
        "Key0" => KeyCode::Key0, "Key1" => KeyCode::Key1, "Key2" => KeyCode::Key2,
        "Key3" => KeyCode::Key3, "Key4" => KeyCode::Key4, "Key5" => KeyCode::Key5,
        "Key6" => KeyCode::Key6, "Key7" => KeyCode::Key7, "Key8" => KeyCode::Key8,
        "Key9" => KeyCode::Key9,
        "Minus" => KeyCode::Minus, "Equal" => KeyCode::Equal, "Apostrophe" => KeyCode::Apostrophe,
        "Comma" => KeyCode::Comma, "Period" => KeyCode::Period, "Slash" => KeyCode::Slash,
        "Semicolon" => KeyCode::Semicolon, "LeftBracket" => KeyCode::LeftBracket,
        "RightBracket" => KeyCode::RightBracket, "GraveAccent" => KeyCode::GraveAccent,
        "F1" => KeyCode::F1, "F2" => KeyCode::F2, "F3" => KeyCode::F3, "F4" => KeyCode::F4,
        "F5" => KeyCode::F5, "F6" => KeyCode::F6, "F7" => KeyCode::F7, "F8" => KeyCode::F8,
        "F9" => KeyCode::F9, "F10" => KeyCode::F10, "F11" => KeyCode::F11, "F12" => KeyCode::F12,
        _ => return None,
    })
}

fn contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.x && x <= rect.x + rect.w && y >= rect.y && y <= rect.y + rect.h
}

fn draw_menu_button(rect: Rect, label: &str, hover: bool, fonts: &GameFonts) {
    let fill = if hover { Color::new(0.28, 0.13, 0.11, 1.0) } else { Color::new(0.09, 0.10, 0.15, 1.0) };
    let edge = if hover { GOLD } else { Color::new(0.30, 0.34, 0.43, 1.0) };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.2, edge);
    let size = if rect.h > 45.0 { 14.0 } else { 11.0 };
    let tw = fonts.measure_heading(label, size).width;
    fonts.draw_heading(label, rect.x + (rect.w - tw) * 0.5, rect.y + rect.h * 0.62, size, if hover { GOLD } else { WHITE });
}
