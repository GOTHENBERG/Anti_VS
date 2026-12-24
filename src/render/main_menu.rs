use macroquad::prelude::*;
use serde::{Deserialize, Serialize};
use crate::render::font::GameFonts;

mod config;
mod invite_field;
mod packs;
mod preferences;
mod theatre;
use crate::render::textures::GameTextures;
use crate::render::settings as ui;
pub(crate) use preferences::{Hotkey, MOB_SLOTS};


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameRole {
    Director,
    Boss,
}

#[derive(Clone, Debug)]
pub enum MenuAction {
    Quit,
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
    volumes: preferences::Volumes,
    hotkeys: std::collections::BTreeMap<String, String>,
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
            volumes: preferences::Volumes::default(),
            hotkeys: Default::default(),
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


}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuScreen { Home, Solo, Network, Settings, Profile }

pub struct MainMenu {
    pub settings: PlayerSettings,
    pub(crate) settings_revision: u64,
    editing_nickname: bool,
    rebinding: Option<Hotkey>,
    preferences: preferences::PreferencesView,
    screen: MenuScreen,
    network_host: bool,
    connection_mode: ConnectionMode,
    network_field: Option<NetworkField>,
    host_bind_address: String,
    host_match_minutes: String,
    host_address: String,
    invite: invite_field::InviteField,
    iroh_host_role: GameRole,
    notice: Option<String>,
    settings_notice: Option<String>,
}

impl MainMenu {
    pub fn load() -> Self {
        let (settings, settings_notice) = config::load(std::path::Path::new(config::PATH));
        Self {
            settings,
            settings_revision: 0,
            editing_nickname: false,
            rebinding: None,
            preferences: preferences::PreferencesView::default(),
            screen: MenuScreen::Home,
            network_host: true,
            connection_mode: ConnectionMode::Internet,
            network_field: None,
            host_bind_address: "0.0.0.0:45678".to_string(),
            host_match_minutes: "17".to_string(),
            host_address: "26.0.0.1:45678".to_string(),
            invite: invite_field::InviteField::default(),
            iroh_host_role: GameRole::Director,
            notice: None,
            settings_notice,
        }
    }

    fn save_settings(&mut self) {
        self.settings_revision = self.settings_revision.wrapping_add(1);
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
        let lines = fonts.wrap_text(notice, 16.0, width - 24.0);
        let height = 14.0 + lines.len() as f32 * 21.0;
        let x = (screen_width() - width) * 0.5;
        let y = screen_height() - height - 12.0;
        let amber = Color::new(1.0, 0.72, 0.38, 1.0);
        draw_rectangle(x, y, width, height, Color::new(0.10, 0.06, 0.07, 0.98));
        draw_rectangle_lines(x, y, width, height, 1.4, amber);
        for (index, line) in lines.iter().enumerate() {
            fonts.draw_text(line, x + 12.0, y + 22.0 + index as f32 * 21.0, 16.0, amber);
        }
    }

    pub fn set_notice(&mut self, notice: String) {
        self.notice = Some(notice);
    }

    /// A committed navigation action, not hover, free typing or an empty click.
    pub(crate) fn draw_with_audio(
        &mut self, fonts: &GameFonts, textures: &mut GameTextures, audio: &mut crate::audio::AudioManager,
    ) -> Option<MenuAction> {
        let selection = |m: &Self| (
            m.screen, m.network_host, m.connection_mode,
            m.iroh_host_role, m.settings.skin, m.settings.mob_pack,
        );
        let before = selection(self);
        let action = self.draw_inner(fonts, textures, Some(audio));
        if action.is_some() || selection(self) != before {
            audio.handle_event(crate::audio::AudioEvent::UiClick);
        }
        action
    }

    pub fn draw(&mut self, fonts: &GameFonts, textures: &mut GameTextures) -> Option<MenuAction> {
        self.draw_inner(fonts, textures, None)
    }

    fn navigate(&mut self, screen: MenuScreen) {
        self.screen = screen;
        self.editing_nickname = false;
        self.reset_preferences_view();
        self.network_field = None;
        self.notice = None;
    }

    fn draw_inner(
        &mut self, fonts: &GameFonts, textures: &mut GameTextures,
        audio: Option<&mut crate::audio::AudioManager>,
    ) -> Option<MenuAction> {
        let panel = ui::root_panel(990.0);
        theatre::backdrop(panel, textures, self.settings.skin);
        ui::title(fonts, panel, "Reverse Survivor");
        let columns = ui::two_columns(panel);
        if !matches!(self.screen, MenuScreen::Home | MenuScreen::Settings)
            && !self.editing_nickname
            && is_key_pressed(KeyCode::Escape)
        {
            self.navigate(MenuScreen::Home);
            return None;
        }
        if self.screen == MenuScreen::Home || columns.is_some() {
            let nav = columns.map_or_else(|| ui::content(panel), |(left, _)| left);
            ui::card(nav);
            let mut row = ui::Rows::new(nav);
            ui::heading(fonts, row.next(), "Штаб");
            for (target, label) in [
                (MenuScreen::Solo, "Одиночная игра"),
                (MenuScreen::Network, "Сетевая игра"),
                (MenuScreen::Settings, "Настройки"),
                (MenuScreen::Profile, "Профиль"),
            ] {
                if ui::button(fonts, row.next(), label, self.screen == target) {
                    self.navigate(target);
                    // The same frame's mouse click cannot activate a newly opened view.
                    return None;
                }
            }
            if ui::button(fonts, row.next(), "Выход", false) {
                return Some(MenuAction::Quit);
            }
        }
        let mut area = columns.map_or_else(|| ui::content(panel), |(_, right)| right);
        if self.screen != MenuScreen::Home && columns.is_none() {
            if ui::button(fonts, Rect::new(area.x, area.y, area.w, 40.0), "Назад в штаб", false)
            {
                self.navigate(MenuScreen::Home);
                return None;
            }
            area.y += 49.0;
            area.h -= 49.0;
        }
        if self.screen != MenuScreen::Home || columns.is_some() {
            ui::card(area);
        }
        let action = match self.screen {
            MenuScreen::Home if columns.is_some() => {
                let mut row = ui::Rows::new(area);
                ui::heading(fonts, row.next(), "Арена, которая учится");
                ui::label(fonts, row.next(), "Выберите роль или соберите друзей.", LIGHTGRAY);
                None
            }
            MenuScreen::Home => None,
            MenuScreen::Solo => {
                let mut row = ui::Rows::new(area);
                ui::heading(fonts, row.next(), "Одиночная игра");
                let mut action = None;
                for (role, label, explanation) in [
                    (GameRole::Director, "Играть за Директора", "Боссом управляет ИИ."),
                    (GameRole::Boss, "Играть за Босса", "Директором управляет ИИ."),
                ] {
                    if ui::button(fonts, row.next(), label, true) {
                        action = Some(MenuAction::Local(role));
                    }
                    ui::label(fonts, row.next(), explanation, LIGHTGRAY);
                }
                if action.is_some() && self.settings.nickname.trim().is_empty() {
                    self.settings.nickname = "Игрок".into();
                    self.save_settings();
                }
                action
            }
            MenuScreen::Network => self.draw_multiplayer(fonts, area),
            MenuScreen::Profile => {
                self.draw_profile(fonts, textures, area);
                None
            }
            MenuScreen::Settings => {
                if let Some(audio) = audio {
                    if self.draw_preferences(fonts, area, audio) {
                        self.navigate(MenuScreen::Home);
                    }
                }
                None
            }
        };
        self.draw_settings_notice(fonts);
        action
    }

    fn draw_profile(&mut self, fonts: &GameFonts, textures: &mut GameTextures, area: Rect) {
        let mut row = ui::Rows::new(area);
        ui::heading(fonts, row.next(), "Профиль");
        ui::label(fonts, row.next(), "Никнейм", LIGHTGRAY);
        let name_rect = row.next();
        ui::field(fonts, name_rect, &self.settings.nickname, self.editing_nickname);
        if is_mouse_button_pressed(MouseButton::Left) {
            self.editing_nickname = ui::hover(name_rect);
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
                changed |= self.settings.nickname.pop().is_some();
            }
            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Escape) {
                self.editing_nickname = false;
            }
            if changed {
                self.save_settings();
            }
        }
        ui::label(fonts, row.next(), "Образ Босса", LIGHTGRAY);
        let [left, current, right] = ui::stepper(row.next());
        let delta = if ui::button(fonts, left, "‹", false) { 4 }
            else if ui::button(fonts, right, "›", false) { 1 } else { 0 };
        if delta != 0 {
            self.settings.skin = (self.settings.skin + delta) % 5;
            self.save_settings();
        }
        let names = ["Алый рыцарь", "Ледяной страж", "Лесной дух", "Сумрачный", "Золотой"];
        ui::label(fonts, current, names[self.settings.skin as usize], GOLD);
        let artwork = row.next();
        self.draw_mob_packs(fonts, textures, Rect::new(artwork.x, artwork.y, artwork.w, 48.0));
    }

    fn draw_multiplayer(&mut self, fonts: &GameFonts, area: Rect) -> Option<MenuAction> {
        let mut row = ui::Rows::new(area);
        ui::heading(fonts, row.next(), "Сетевая игра");
        let [host, guest] = ui::pair(row.next());
        let [wan, lan] = ui::pair(row.next());
        let mut changed = false;
        if ui::button(fonts, host, "Создать комнату", self.network_host) && !self.network_host {
            self.network_host = true;
            changed = true;
        }
        if ui::button(fonts, guest, "Войти по коду", !self.network_host) && self.network_host {
            self.network_host = false;
            changed = true;
        }
        let internet = self.connection_mode == ConnectionMode::Internet;
        if ui::button(fonts, wan, "Интернет (IROH)", internet) && !internet {
            self.connection_mode = ConnectionMode::Internet;
            changed = true;
        }
        if ui::button(fonts, lan, "LAN / VPN", !internet) && internet {
            self.connection_mode = ConnectionMode::Lan;
            changed = true;
        }
        if changed {
            self.network_field = None;
            self.notice = None;
        }
        let internet = self.connection_mode == ConnectionMode::Internet;
        let submit = if self.network_host {
            if internet {
                let [director, boss] = ui::pair(row.next());
                if ui::button(fonts, director, "Директор", self.iroh_host_role == GameRole::Director) {
                    self.iroh_host_role = GameRole::Director;
                }
                if ui::button(fonts, boss, "Босс", self.iroh_host_role == GameRole::Boss) {
                    self.iroh_host_role = GameRole::Boss;
                }
                let hint = match self.iroh_host_role {
                    GameRole::Boss => "Вы и друзья — Боссы. Директор — ИИ.",
                    GameRole::Director => "Вы — Директор, друзья — Боссы.",
                };
                ui::label(fonts, row.next(), hint, LIGHTGRAY);
            } else {
                ui::label(fonts, row.next(), "Адрес и порт привязки", LIGHTGRAY);
                self.network_input(fonts, row.next(), NetworkField::HostBind);
            }
            ui::label(fonts, row.next(), "Таймер матча (1–180 мин)", LIGHTGRAY);
            self.network_input(fonts, row.next(), NetworkField::MatchMinutes);
            ui::button(fonts, row.next(), "Создать комнату", true)
        } else {
            let hint = if internet {
                "Попросите у хоста приглашение."
            } else {
                "Подключение к Директору по LAN / VPN."
            };
            ui::label(fonts, row.next(), hint, LIGHTGRAY);
            if internet {
                let row_rect = row.next();
                let input = Rect::new(row_rect.x, row_rect.y, row_rect.w - 106.0, row_rect.h);
                let paste = Rect::new(input.right() + 8.0, input.y, 98.0, input.h);
                let paste = ui::button(fonts, paste, "Вставить", false);
                let active = self.network_field == Some(NetworkField::Invite);
                self.network_field = self.invite.draw(input, active, paste, fonts).then_some(NetworkField::Invite);
                ui::label(fonts, row.next(), "Ctrl+A: выделить весь код", LIGHTGRAY);
            } else {
                ui::label(fonts, row.next(), "Адрес и порт хоста", LIGHTGRAY);
                self.network_input(fonts, row.next(), NetworkField::HostAddress);
            }
            ui::button(fonts, row.next(), "Подключиться за Босса", true)
        };
        if submit {
            if self.network_host {
                if let Some(rules) = self.host_match_minutes.trim().parse::<f32>().ok()
                    .and_then(crate::core::time::MatchRules::from_host_minutes)
                {
                    return Some(if internet {
                        MenuAction::HostIroh { role: self.iroh_host_role, rules }
                    } else {
                        MenuAction::Host { bind_address: self.host_bind_address.trim().to_string(), rules }
                    });
                }
                self.notice = Some("Укажите длительность матча от 1 до 180 минут.".into());
            } else {
                let address = if internet { self.invite.text().trim() } else { self.host_address.trim() };
                if !address.is_empty() {
                    return Some(if internet {
                        MenuAction::JoinIroh { invite: address.to_owned() }
                    } else {
                        MenuAction::Join { address: address.to_owned() }
                    });
                }
                self.notice = Some(if internet { "Вставьте приглашение хоста." }
                    else { "Введите адрес хоста." }.into());
            }
        }
        if let Some(notice) = &self.notice {
            ui::label(fonts, row.next(), notice, Color::from_hex(0xffa797));
        }
        None
    }

    fn network_input(&mut self, fonts: &GameFonts, rect: Rect, field: NetworkField) {
        if ui::clicked(rect) {
            self.network_field = Some(field);
        } else if is_mouse_button_pressed(MouseButton::Left) && self.network_field == Some(field) {
            self.network_field = None;
        }
        let value = match field {
            NetworkField::HostBind => &mut self.host_bind_address,
            NetworkField::MatchMinutes => &mut self.host_match_minutes,
            NetworkField::HostAddress => &mut self.host_address,
            NetworkField::Invite => unreachable!("invitation has its own editor"),
        };
        let active = self.network_field == Some(field);
        if active {
            let limit = if field == NetworkField::MatchMinutes { 4 } else { 256 };
            while let Some(ch) = get_char_pressed() {
                let ok = match field {
                    NetworkField::MatchMinutes => ch.is_ascii_digit() || ch == '.',
                    _ => ch.is_ascii_alphanumeric() || ".:-[]%".contains(ch),
                };
                if ok && value.len() < limit {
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
        ui::field(fonts, rect, value, active);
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
