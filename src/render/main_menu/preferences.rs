//! Local preferences and raw-key translation. Simulation and wire commands are unchanged.
use super::{BossControlScheme, MainMenu, PlayerControl, PlayerSettings, parse_key_code};
use crate::{audio::{AudioEvent, AudioManager}, render::{font::GameFonts, settings as ui}};
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group { Boss, Director, Camera, Common }

impl Group {
    const ALL: [Self; 4] = [Self::Boss, Self::Director, Self::Camera, Self::Common];
    const fn name(self) -> &'static str {
        match self { Self::Boss => "Босс", Self::Director => "Директор", Self::Camera => "Камера", Self::Common => "Общее" }
    }
}

macro_rules! bindings {
    ( $( $action:ident $group:ident $default:ident $label:literal $([$boss:ident])?; )* ) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Hotkey { $( $action, )* }
        impl Hotkey {
            const ALL: &'static [Self] = &[ $( Self::$action, )* ];
            const fn id(self) -> &'static str { match self { $( Self::$action => stringify!($action), )* } }
            const fn label(self) -> &'static str { match self { $( Self::$action => $label, )* } }
            const fn group(self) -> Group { match self { $( Self::$action => Group::$group, )* } }
            const fn default_key(self) -> KeyCode { match self { $( Self::$action => KeyCode::$default, )* } }
            const fn legacy(self) -> Option<PlayerControl> {
                match self { $( $( Self::$action => Some(PlayerControl::$boss), )? )* _ => None }
            }
        }
    };
}

bindings! {
    BossUp Boss W "Движение вверх" [Up];
    BossDown Boss S "Движение вниз" [Down];
    BossLeft Boss A "Движение влево" [Left];
    BossRight Boss D "Движение вправо" [Right];
    BossDash Boss Space "Рывок" [Dash];
    BossStop Boss S "Стоп (RTS)" [Stop];
    BossQueue Boss LeftShift "Очередь приказов (RTS)";
    Mob1 Director Q "Отряд / алтарь 1";
    Mob2 Director W "Отряд / алтарь 2";
    Mob3 Director E "Отряд / алтарь 3";
    Mob4 Director R "Отряд / алтарь 4";
    Mob5 Director A "Отряд / алтарь 5";
    Mob6 Director S "Отряд / алтарь 6";
    Mob7 Director D "Отряд / алтарь 7";
    Mob8 Director F "Отряд / алтарь 8";
    PageNext Director Tab "Следующая страница";
    Page1 Director Key1 "Страница 1";
    Page2 Director Key2 "Страница 2";
    Page3 Director Key3 "Страница 3";
    Grade1 Director Z "Улучшение 1";
    Grade2 Director X "Улучшение 2";
    Grade3 Director C "Улучшение 3";
    Wall Common B "Строить баррикаду";
    MaxBatch Director LeftShift "Потратить все ресурсы";
    AltarMode Director LeftControl "Модификатор алтаря";
    CameraUp Camera Up "Камера вверх";
    CameraDown Camera Down "Камера вниз";
    CameraLeft Camera Left "Камера влево";
    CameraRight Camera Right "Камера вправо";
    CameraFast Camera LeftShift "Быстрая камера";
    CameraCenter Camera Space "Камера за Боссом";
    Mute Common M "Выключить звук";
    Codex Common I "Кодекс";
    TrackNext Common N "Следующий трек";
    TrackPrev Common P "Предыдущий трек";
    ControlMode Common F2 "Режим Босса";
    CopyInvite Common F10 "Скопировать приглашение";
    Screenshot Common F12 "Скриншот";
}

pub(crate) const MOB_SLOTS: [Hotkey; 8] = [Hotkey::Mob1, Hotkey::Mob2, Hotkey::Mob3, Hotkey::Mob4,
    Hotkey::Mob5, Hotkey::Mob6, Hotkey::Mob7, Hotkey::Mob8];

impl PlayerSettings {
    pub(crate) fn hotkey(&self, action: Hotkey) -> KeyCode {
        if let Some(legacy) = action.legacy() {
            return self.key_for(legacy);
        }
        self.hotkeys.get(action.id()).and_then(|key| parse_key_code(key)).unwrap_or(action.default_key())
    }

    pub(crate) fn pressed(&self, action: Hotkey) -> bool {
        is_key_pressed(self.hotkey(action))
    }

    pub(crate) fn down(&self, action: Hotkey) -> bool {
        let key = self.hotkey(action);
        is_key_down(key) || alternate(action, key).is_some_and(is_key_down)
    }
    pub(crate) fn hotkey_name(&self, action: Hotkey) -> String {
        pretty_key(self.hotkey(action))
    }

    fn set_hotkey(&mut self, action: Hotkey, key: KeyCode) {
        if let Some(legacy) = action.legacy() {
            self.set_key(legacy, key);
        } else if key == action.default_key() {
            self.hotkeys.remove(action.id());
        } else {
            self.hotkeys.insert(action.id().to_owned(), format!("{key:?}"));
        }
    }

    fn conflicts(&self, action: Hotkey, key: KeyCode) -> impl Iterator<Item = Hotkey> + '_ {
        Hotkey::ALL.iter().copied().filter(move |&other| {
            incompatible(action, key, other, self.hotkey(other))
        })
    }

    fn can_swap(&self, action: Hotkey, other: Hotkey, key: KeyCode) -> bool {
        let old = self.hotkey(action);
        !incompatible(action, key, other, old)
            && !self.conflicts(action, key).any(|hit| hit != other)
            && !self.conflicts(other, old).any(|hit| hit != action)
    }

    fn reset_group(&mut self, group: Group) -> bool {
        let actions = Hotkey::ALL.iter().copied().filter(|key| key.group() == group);
        if actions.clone().any(|action| {
            self.conflicts(action, action.default_key()).any(|hit| hit.group() != group)
        }) {
            return false;
        }
        for action in actions {
            self.set_hotkey(action, action.default_key());
        }
        true
    }

    pub(crate) fn boss_controls_hint(&self) -> String {
        match self.control_scheme {
            BossControlScheme::DirectKeyboard => format!("Ходьба: {} / {} / {} / {}; рывок: {}",
                self.hotkey_name(Hotkey::BossUp), self.hotkey_name(Hotkey::BossLeft),
                self.hotkey_name(Hotkey::BossDown), self.hotkey_name(Hotkey::BossRight), self.hotkey_name(Hotkey::BossDash)),
            BossControlScheme::MouseRts => format!("ПКМ: движение; {}: очередь; {}: стоп; {}: рывок",
                self.hotkey_name(Hotkey::BossQueue), self.hotkey_name(Hotkey::BossStop), self.hotkey_name(Hotkey::BossDash)),
        }
    }
}

fn alternate(action: Hotkey, key: KeyCode) -> Option<KeyCode> {
    if key != action.default_key() { return None; }
    match action {
        Hotkey::BossQueue | Hotkey::MaxBatch => Some(KeyCode::RightShift),
        Hotkey::AltarMode => Some(KeyCode::RightControl),
        _ => None,
    }
}

fn incompatible(a: Hotkey, key: KeyCode, b: Hotkey, other: KeyCode) -> bool {
    if a == b || matches!((a.group(), b.group()), (Group::Boss, Group::Director) | (Group::Director, Group::Boss)) {
        return false;
    }
    let direct_motion = |action| matches!(action, Hotkey::BossUp | Hotkey::BossDown | Hotkey::BossLeft | Hotkey::BossRight);
    let rts_only = |action| matches!(action, Hotkey::BossStop | Hotkey::BossQueue);
    if (direct_motion(a) && rts_only(b)) || (rts_only(a) && direct_motion(b)) {
        return false;
    }
    let overlaps = key == other || alternate(a, key) == Some(other) || alternate(b, other) == Some(key);
    overlaps && !(key == a.default_key() && other == b.default_key())
}
fn pretty_key(key: KeyCode) -> String {
    match key {
        KeyCode::Space => "Пробел".into(),
        KeyCode::Up => "Вверх".into(),
        KeyCode::Down => "Вниз".into(),
        KeyCode::Left => "Влево".into(),
        KeyCode::Right => "Вправо".into(),
        KeyCode::LeftShift => "Лев. Shift".into(),
        KeyCode::RightShift => "Прав. Shift".into(),
        KeyCode::LeftControl => "Лев. Ctrl".into(),
        KeyCode::RightControl => "Прав. Ctrl".into(),
        _ => format!("{key:?}").trim_start_matches("Key").to_string(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Volumes {
    master: u8,
    music: u8,
    effects: u8,
}

impl Default for Volumes {
    fn default() -> Self { Self { master: 100, music: 3, effects: 10 } }
}

impl Volumes {
    pub(super) fn normalized(&mut self) {
        self.master = self.master.min(100);
        self.music = self.music.min(100);
        self.effects = self.effects.min(100);
    }

    fn gains(self) -> (f32, f32) {
        let master = f32::from(self.master) / 100.0;
        (master * f32::from(self.music) / 100.0, master * f32::from(self.effects) / 100.0)
    }

    fn apply(self, audio: &mut AudioManager) {
        // Scale the two existing mix buses, preserving spatial attenuation.
        let (music, effects) = self.gains();
        audio.set_music_volume(music);
        audio.set_sfx_volume(effects);
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Tab { #[default] Audio, Controls }

#[derive(Default)]
pub(super) struct PreferencesView {
    tab: Tab,
    group: usize,
    page: usize,
    conflict: Option<(Hotkey, Hotkey, KeyCode)>,
    warning: Option<&'static str>,
    slider: Option<usize>,
    dirty_audio: bool,
}

impl MainMenu {
    pub(crate) fn apply_mix(&self, audio: &mut AudioManager) {
        self.settings.volumes.apply(audio);
    }

    pub(crate) fn reset_preferences_view(&mut self) {
        if self.preferences.dirty_audio {
            self.save_settings();
        }
        self.preferences = PreferencesView::default();
        self.rebinding = None;
    }

    /// Returns true when the caller should close this view.
    pub(crate) fn draw_preferences(&mut self, fonts: &GameFonts, area: Rect, audio: &mut AudioManager) -> bool {
        let mut rows = ui::Rows::new(area);
        ui::heading(fonts, rows.next(), "Настройки");
        let [sound, controls] = ui::pair(rows.next());
        if ui::button(fonts, sound, "Звук", self.preferences.tab == Tab::Audio) {
            self.preferences.tab = Tab::Audio;
            self.rebinding = None;
            self.preferences.conflict = None;
        }
        if ui::button(fonts, controls, "Управление", self.preferences.tab == Tab::Controls) {
            self.preferences.tab = Tab::Controls;
        }
        let back = ui::button(fonts, rows.next(), "Назад", false);
        if back || (is_key_pressed(KeyCode::Escape) && self.rebinding.is_none() && self.preferences.conflict.is_none()) {
            self.reset_preferences_view();
            return true;
        }
        match self.preferences.tab {
            Tab::Audio => self.draw_volume(fonts, &mut rows, audio),
            Tab::Controls => self.draw_bindings(fonts, &mut rows),
        }
        if self.preferences.dirty_audio && !is_mouse_button_down(MouseButton::Left) {
            self.preferences.dirty_audio = false;
            self.save_settings();
        }
        false
    }

    fn draw_volume(&mut self, fonts: &GameFonts, rows: &mut ui::Rows, audio: &mut AudioManager) {
        let volumes = &mut self.settings.volumes;
        for (index, (label, value)) in [
            ("Общая громкость", &mut volumes.master),
            ("Музыка", &mut volumes.music),
            ("Эффекты", &mut volumes.effects),
        ].into_iter().enumerate() {
            let row = rows.next();
            let cut = row.w * 0.53;
            ui::label(fonts, Rect::new(row.x, row.y, cut, row.h), &format!("{label}  {value}%"), WHITE);
            let control = Rect::new(row.x + cut, row.y, row.w - cut, row.h);
            let [minus, bar, plus] = ui::stepper(control);
            let mut target = *value;
            if ui::button(fonts, minus, "−", false) { target = target.saturating_sub(1); }
            if ui::button(fonts, plus, "+", false) { target = (target + 1).min(100); }
            if ui::clicked(bar) { self.preferences.slider = Some(index); }
            if self.preferences.slider == Some(index) && is_mouse_button_down(MouseButton::Left) {
                target = (((mouse_position().0 - bar.x) / bar.w).clamp(0.0, 1.0) * 100.0).round() as u8;
            }
            ui::card(bar);
            draw_rectangle(bar.x + 1.0, bar.center().y - 3.0, (bar.w - 2.0).max(0.0) * f32::from(target) / 100.0, 6.0, GOLD);
            if *value != target {
                *value = target;
                self.preferences.dirty_audio = true;
            }
        }
        if !is_mouse_button_down(MouseButton::Left) {
            self.preferences.slider = None;
        }
        if self.preferences.dirty_audio {
            self.apply_mix(audio);
        }
        let [mute, preview] = ui::pair(rows.next());
        if ui::button(fonts, mute, if audio.is_muted { "Включить звук" } else { "Заглушить" }, false) {
            audio.toggle_mute();
        }
        if ui::button(fonts, preview, "Проверить эффект", false) {
            audio.handle_event(AudioEvent::UiClick);
        }
        ui::label(fonts, rows.next(), audio.get_current_track_title(), LIGHTGRAY);
        let [prev, shuffle, next] = {
            let r = rows.next();
            [Rect::new(r.x, r.y, r.w * 0.30, r.h),
                Rect::new(r.x + r.w * 0.33, r.y, r.w * 0.34, r.h),
                Rect::new(r.x + r.w * 0.70, r.y, r.w * 0.30, r.h)]
        };
        if ui::button(fonts, prev, "Пред.", false) { audio.prev_track(); }
        if ui::button(fonts, shuffle, "Случайный", false) { audio.shuffle_start(); }
        if ui::button(fonts, next, "След.", false) { audio.next_track(); }
    }

    fn draw_bindings(&mut self, fonts: &GameFonts, rows: &mut ui::Rows) {
        if let Some((action, other, key)) = self.preferences.conflict {
            ui::label(fonts, rows.next(), &format!("{} уже занята: {}", pretty_key(key), other.label()), GOLD);
            let [cancel, swap] = ui::pair(rows.next());
            if ui::button(fonts, cancel, "Отмена", false) || is_key_pressed(KeyCode::Escape) {
                self.preferences.conflict = None;
            } else if ui::button(fonts, swap, "Обменять", true) {
                let old = self.settings.hotkey(action);
                self.settings.set_hotkey(action, key);
                self.settings.set_hotkey(other, old);
                self.preferences.conflict = None;
                self.save_settings();
            }
            return;
        }
        let groups = Group::ALL;
        let [prev, label, next] = ui::stepper(rows.next());
        let mut requested_group = self.preferences.group;
        if ui::button(fonts, prev, "‹", false) { requested_group = (requested_group + groups.len() - 1) % groups.len(); }
        if ui::button(fonts, next, "›", false) { requested_group = (requested_group + 1) % groups.len(); }
        if requested_group != self.preferences.group {
            self.preferences.group = requested_group;
            self.preferences.page = 0;
            self.rebinding = None;
            self.preferences.warning = None;
        }
        let group = groups[self.preferences.group];
        ui::label(fonts, label, group.name(), GOLD);
        let actions = Hotkey::ALL.iter().copied().filter(|key| key.group() == group);
        let pages = actions.clone().count().div_ceil(3);
        let start = self.preferences.page * 3;
        let waiting = self.rebinding;
        for offset in 0..3 {
            let row = rows.next();
            if let Some(action) = actions.clone().nth(start + offset) {
                let text = if waiting == Some(action) { "Нажмите клавишу…".into() } else {
                    format!("{}   ·   {}", action.label(), self.settings.hotkey_name(action))
                };
                if ui::button(fonts, row, &text, waiting == Some(action)) {
                    self.rebinding = Some(action);
                    self.preferences.warning = None;
                }
            }
        }
        let [prev, label, next] = ui::stepper(rows.next());
        let [reset, mode] = ui::pair(rows.next());
        if ui::button(fonts, prev, "‹", false) && self.preferences.page > 0 {
            self.preferences.page -= 1;
            self.rebinding = None;
        }
        if ui::button(fonts, next, "›", false) && self.preferences.page + 1 < pages {
            self.preferences.page += 1;
            self.rebinding = None;
        }
        if let Some(warning) = self.preferences.warning {
            ui::label(fonts, label, warning, GOLD);
        } else {
            ui::label(fonts, label, &format!("Страница {} из {}", self.preferences.page + 1, pages), LIGHTGRAY);
        }
        if ui::button(fonts, reset, "Сбросить группу", false) {
            self.rebinding = None;
            if self.settings.reset_group(group) {
                self.preferences.warning = None;
                self.save_settings();
            } else {
                self.preferences.warning = Some("Сначала освободите клавиши другой группы.");
            }
        }
        if group == Group::Boss && ui::button(fonts, mode,
            match self.settings.control_scheme { BossControlScheme::DirectKeyboard => "Схема: клавиши", BossControlScheme::MouseRts => "Схема: RTS" }, false)
        {
            self.toggle_control_scheme();
        }
        if let Some(action) = self.rebinding.filter(|_| self.rebinding == waiting) {
            if is_key_pressed(KeyCode::Escape) {
                self.rebinding = None;
            } else if let Some(key) = get_last_key_pressed().filter(|&key| is_key_pressed(key)) {
                if key == KeyCode::Enter || parse_key_code(&format!("{key:?}")).is_none() {
                    self.preferences.warning = Some("Эта клавиша недоступна.");
                } else if self.settings.hotkey(action) == key {
                    self.rebinding = None;
                } else if let Some(other) = self.settings.conflicts(action, key).next() {
                    if self.settings.can_swap(action, other, key) {
                        self.preferences.conflict = Some((action, other, key));
                        self.rebinding = None;
                    } else {
                        self.preferences.warning = Some("Клавиша уже занята. Выберите другую.");
                    }
                } else {
                    self.settings.set_hotkey(action, key);
                    self.save_settings();
                    self.rebinding = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_keeps_existing_default_levels_and_scales_both_buses() {
        assert_eq!(Volumes::default().gains(), (0.03, 0.10));
        assert_eq!(Volumes { master: 50, music: 20, effects: 40 }.gains(), (0.10, 0.20));
        assert_eq!(Volumes { master: 0, music: 20, effects: 40 }.gains(), (0.0, 0.0));
    }
    #[test]
    fn legacy_defaults_preserve_deliberate_collisions_and_detect_new_ones() {
        let settings = PlayerSettings::default();
        assert_eq!(settings.hotkey(Hotkey::BossDash), KeyCode::Space);
        assert_eq!(settings.hotkey(Hotkey::CameraCenter), KeyCode::Space);
        assert_eq!(settings.hotkey(Hotkey::BossStop), KeyCode::S);
        assert_eq!(settings.conflicts(Hotkey::BossStop, KeyCode::S).count(), 0);
        assert_eq!(settings.conflicts(Hotkey::BossUp, KeyCode::A).next(), Some(Hotkey::BossLeft));
        assert!(settings.can_swap(Hotkey::BossUp, Hotkey::BossLeft, KeyCode::A));
        assert!(!settings.can_swap(Hotkey::BossUp, Hotkey::Mute, KeyCode::M));
    }

    #[test]
    fn aliases_and_group_reset_are_checked_before_committing() {
        let mut settings = PlayerSettings::default();
        assert_eq!(settings.conflicts(Hotkey::Mob1, KeyCode::RightControl).next(), Some(Hotkey::AltarMode));
        assert!(settings.conflicts(Hotkey::Wall, KeyCode::A).any(|hit| hit == Hotkey::BossLeft));
        assert_eq!(settings.conflicts(Hotkey::Mute, KeyCode::RightShift).count(), 2);
        settings.set_hotkey(Hotkey::Mute, KeyCode::F3);
        settings.set_hotkey(Hotkey::Mob1, KeyCode::M);
        assert!(!settings.reset_group(Group::Common));
        assert_eq!(settings.hotkey(Hotkey::Mute), KeyCode::F3);
        assert!(settings.reset_group(Group::Director));
        assert!(settings.reset_group(Group::Common));
        assert_eq!(settings.hotkey(Hotkey::Mute), KeyCode::M);
    }

    #[test]
    fn bindings_round_trip_with_legacy_fields() {
        let mut settings: PlayerSettings = serde_json::from_str(r#"{"move_left":"J"}"#).unwrap();
        assert_eq!(settings.volumes, Volumes::default());
        assert_eq!(settings.hotkey(Hotkey::BossLeft), KeyCode::J);
        settings.set_hotkey(Hotkey::Page1, KeyCode::F4);
        let roundtrip: PlayerSettings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
        assert_eq!(roundtrip.hotkey(Hotkey::Page1), KeyCode::F4);
        assert_eq!(roundtrip.hotkey(Hotkey::BossLeft), KeyCode::J);
    }
}
