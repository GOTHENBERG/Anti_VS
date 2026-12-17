use macroquad::audio::{load_sound, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};

pub use anti_vs_sim::presentation::AudioEvent;
mod foley;
pub(crate) use foley::HitStamp;
use std::cell::RefCell;

pub struct MusicTrack {
    pub title: &'static str,
    pub sound: Sound,
    pub duration: f32,
}

pub struct AudioManager {
    pub playlist: Vec<MusicTrack>,
    pub current_track_idx: usize,
    pub track_elapsed: f32,
    pub is_music_playing: bool,
    pub is_muted: bool,
    pub sfx_volume: f32,    // По умолчанию 10% (0.10)
    pub music_volume: f32,  // По умолчанию 3% (0.03)

    foley: RefCell<foley::Foley>,
    atelier: Vec<[Option<Sound>; 2]>,
    hit_alternate: Option<Sound>,
    pub(crate) dash_alternate: Option<Sound>,
    pub boss_hit: Option<Sound>,
    pub boss_dash: Option<Sound>,
    pub boss_level_up: Option<Sound>,
    pub boss_death: Option<Sound>,
    pub blade_slash: Option<Sound>,
    pub fire_blast: Option<Sound>,
    pub laser_beam: Option<Sound>,
    pub arcane_scepter: Option<Sound>,
    pub lightning_strike: Option<Sound>,
    pub ice_freeze: Option<Sound>,
    pub rocket_swarm: Option<Sound>,
    pub summon_mob: Option<Sound>,
    pub altar_build: Option<Sound>,
    pub upgrade_grade: Option<Sound>,
    pub ui_click: Option<Sound>,
    pub book_open: Option<Sound>,
    pub book_close: Option<Sound>,
    pub obelisk_activate: Option<Sound>,
}

impl AudioManager {
    pub async fn load() -> Self {
        Self::load_sfx(Self::load_playlist().await).await
    }

    pub(crate) async fn load_playlist() -> Vec<MusicTrack> {
        // Динамичный, энергичный джазовый и симфонический плейлист для долгих матчей (17+ минут)
        let tracks_def: [(&'static str, &'static str, f32); 9] = [
            ("Faster Does It (Big Band Swing)", "assets/audio/playlist/track_01_faster_does_it.ogg", 181.8),
            ("Fast Talkin (Speakeasy Swing)", "assets/audio/playlist/track_02_fast_talkin.ogg", 59.2),
            ("Hot Swing (Dixie Brass Rush)", "assets/audio/playlist/track_03_hot_swing.ogg", 50.1),
            ("Hep Cats (Uptempo Swing)", "assets/audio/playlist/track_04_hep_cats.ogg", 250.7),
            ("Awesome Call (Funk Jazz Fusion)", "assets/audio/playlist/track_05_awesome_call.ogg", 152.1),
            ("George Street (Shuffle Jazz)", "assets/audio/playlist/track_06_george_street.ogg", 268.3),
            ("In Your Arms (Happy Swing)", "assets/audio/playlist/track_07_in_your_arms.ogg", 168.8),
            ("Cool Blast (Brass Battle)", "assets/audio/playlist/track_08_cool_blast.ogg", 76.6),
            ("Strength Of The Titans (Symphonic)", "assets/audio/playlist/track_09_titans.ogg", 61.9),
        ];

        let mut playlist = Vec::new();
        for (title, path, duration) in tracks_def {
            if let Ok(sound) = load_sound(path).await {
                playlist.push(MusicTrack {
                    title,
                    sound,
                    duration,
                });
            }
        }

        // Резервный fallback на базовую тему, если папка playlist отсутствует
        if playlist.is_empty() {
            if let Ok(sound) = load_sound("assets/audio/music_battle.ogg").await {
                playlist.push(MusicTrack {
                    title: "Catchy Swing (Fallback)",
                    sound,
                    duration: 120.0,
                });
            }
        }

        playlist
    }

    pub(crate) async fn load_sfx(playlist: Vec<MusicTrack>) -> Self {
        let hit_alternate = load_sound("assets/audio/boss_hit_metal.ogg").await.ok();
        let dash_alternate = load_sound("assets/audio/boss_dash.ogg").await.ok();
        let boss_hit = load_sound("assets/audio/boss_hit.ogg").await.ok();
        let boss_dash = load_sound("assets/audio/boss_dash.wav").await.ok();
        let boss_level_up = load_sound("assets/audio/boss_level_up.ogg").await.ok();
        let boss_death = load_sound("assets/audio/boss_death.ogg").await.ok();
        let blade_slash = load_sound("assets/audio/blade_slash.ogg").await.ok();
        let fire_blast = load_sound("assets/audio/fire_blast.ogg").await.ok();
        let laser_beam = load_sound("assets/audio/laser_beam.ogg").await.ok();
        let arcane_scepter = load_sound("assets/audio/magic_wand.ogg").await.ok();
        let lightning_strike = load_sound("assets/audio/lightning_strike.ogg").await.ok();
        let ice_freeze = load_sound("assets/audio/ice_freeze.ogg").await.ok();
        let rocket_swarm = load_sound("assets/audio/rocket_swarm.ogg").await.ok();
        let summon_mob = load_sound("assets/audio/summon_mob.ogg").await.ok();
        let altar_build = load_sound("assets/audio/altar_build.ogg").await.ok();
        let upgrade_grade = load_sound("assets/audio/upgrade_grade.ogg").await.ok();
        let ui_click = load_sound("assets/audio/ui_click.wav").await.ok();
        let book_open = load_sound("assets/audio/book_open.ogg").await.ok();
        let book_close = load_sound("assets/audio/book_close.ogg").await.ok();
        let obelisk_activate = load_sound("assets/audio/obelisk_activate.wav").await.ok();

        let mut atelier = Vec::with_capacity(SCORE.len());
        for row in SCORE {
            let a = load_sound(row.primary).await.ok();
            let b = if let Some(path) = row.alternate { load_sound(path).await.ok() } else { None };
            atelier.push([a, b]);
        }

        Self {
            atelier,
            playlist,
            current_track_idx: 0,
            track_elapsed: 0.0,
            is_music_playing: false,
            is_muted: false,
            sfx_volume: 0.10,   // Звуки по умолчанию на 10%
            music_volume: 0.03, // Музыка по умолчанию на 3%
            foley: RefCell::default(),
            hit_alternate,
            dash_alternate,
            boss_hit,
            boss_dash,
            boss_level_up,
            boss_death,
            blade_slash,
            fire_blast,
            laser_beam,
            arcane_scepter,
            lightning_strike,
            ice_freeze,
            rocket_swarm,
            summon_mob,
            altar_build,
            upgrade_grade,
            ui_click,
            book_open,
            book_close,
            obelisk_activate,
        }
    }

    pub fn start_music(&mut self) {
        if self.playlist.is_empty() { return; }
        if let Some(track) = self.playlist.get(self.current_track_idx) {
            play_sound(
                &track.sound,
                PlaySoundParams {
                    looped: false,
                    volume: if self.is_muted { 0.0 } else { self.music_volume },
                },
            );
            self.is_music_playing = true;
        }
    }

    pub fn stop_music(&mut self) {
        if let Some(track) = self.playlist.get(self.current_track_idx) {
            stop_sound(&track.sound);
            self.is_music_playing = false;
        }
    }

    pub fn next_track(&mut self) {
        if self.playlist.is_empty() { return; }
        self.stop_music();
        self.current_track_idx = (self.current_track_idx + 1) % self.playlist.len();
        self.track_elapsed = 0.0;
        if !self.is_muted {
            self.start_music();
        }
    }

    pub fn prev_track(&mut self) {
        if self.playlist.is_empty() { return; }
        self.stop_music();
        self.current_track_idx = if self.current_track_idx == 0 {
            self.playlist.len() - 1
        } else {
            self.current_track_idx - 1
        };
        self.track_elapsed = 0.0;
        if !self.is_muted {
            self.start_music();
        }
    }

    pub fn shuffle_start(&mut self) {
        if self.playlist.is_empty() { return; }
        self.stop_music();
        self.current_track_idx = crate::core::visual_rand::gen_range(0, self.playlist.len());
        self.track_elapsed = 0.0;
        if !self.is_muted {
            self.start_music();
        }
    }

    pub fn toggle_mute(&mut self) {
        self.is_muted = !self.is_muted;
        if let Some(track) = self.playlist.get(self.current_track_idx) {
            if self.is_muted {
                set_sound_volume(&track.sound, 0.0);
            } else {
                if !self.is_music_playing {
                    self.start_music();
                } else {
                    set_sound_volume(&track.sound, self.music_volume);
                }
            }
        }
    }

    pub fn set_music_volume(&mut self, vol: f32) {
        self.music_volume = vol.clamp(0.0, 1.0);
        if let Some(track) = self.playlist.get(self.current_track_idx) {
            if self.is_music_playing && !self.is_muted {
                set_sound_volume(&track.sound, self.music_volume);
            }
        }
    }

    pub fn set_sfx_volume(&mut self, vol: f32) {
        self.sfx_volume = vol.clamp(0.0, 1.0);
    }

    pub fn get_current_track_title(&self) -> &str {
        self.playlist.get(self.current_track_idx)
            .map(|t| t.title)
            .unwrap_or("Нет трека")
    }

    pub fn get_current_track_progress(&self) -> (f32, f32) {
        if let Some(track) = self.playlist.get(self.current_track_idx) {
            (self.track_elapsed.min(track.duration), track.duration)
        } else {
            (0.0, 1.0)
        }
    }

    pub fn get_current_track_index_and_total(&self) -> (usize, usize) {
        (self.current_track_idx + 1, self.playlist.len())
    }

    /// Обновление времени воспроизведения и пространственное позиционирование:
    /// Музыка исходит от босса. Чем ближе камера к боссу, тем ярче и сочнее звучит музыка;
    /// при удалении камеры на край арены музыка плавно затухает.
    /// Когда трек завершается, автоматически стартует следующий трек плейлиста!
    pub fn update_music(&mut self, dt: f32, cam_pos: macroquad::prelude::Vec2, boss_pos: macroquad::prelude::Vec2) {
        if self.playlist.is_empty() { return; }
        if !self.is_music_playing { return; }

        self.track_elapsed += dt;
        let track_dur = self.playlist[self.current_track_idx].duration;
        if self.track_elapsed >= track_dur {
            self.next_track();
            return;
        }

        if self.is_muted { return; }
        let dist = cam_pos.distance(boss_pos);
        let max_dist = 1800.0;
        let factor = if dist <= 300.0 {
            1.0
        } else {
            let t = ((dist - 300.0) / (max_dist - 300.0)).clamp(0.0, 1.0);
            1.0 - t * 0.82
        };
        let effective_vol = (self.music_volume * factor).clamp(0.0, 1.0);
        if let Some(track) = self.playlist.get(self.current_track_idx) {
            set_sound_volume(&track.sound, effective_vol);
        }
    }

    pub fn update_spatial_music(&mut self, cam_pos: macroquad::prelude::Vec2, boss_pos: macroquad::prelude::Vec2) {
        if self.is_muted || !self.is_music_playing { return; }
        if let Some(track) = self.playlist.get(self.current_track_idx) {
            let dist = cam_pos.distance(boss_pos);
            let max_dist = 1800.0;
            let factor = if dist <= 300.0 {
                1.0
            } else {
                let t = ((dist - 300.0) / (max_dist - 300.0)).clamp(0.0, 1.0);
                1.0 - t * 0.82
            };
            let effective_vol = (self.music_volume * factor).clamp(0.0, 1.0);
            set_sound_volume(&track.sound, effective_vol);
        }
    }

    pub fn handle_event(&self, event: AudioEvent) {
        let _ = self.trigger(event);
    }

    fn trigger(&self, event: AudioEvent) -> bool {
        if self.is_muted || self.sfx_volume <= 0.0 { return false; }
        let (first, second) = match event {
            AudioEvent::BossHit => (self.boss_hit.as_ref(), self.hit_alternate.as_ref()),
            AudioEvent::BossDash => (self.boss_dash.as_ref(), self.dash_alternate.as_ref()),
            AudioEvent::BossLevelUp => (self.boss_level_up.as_ref(), None),
            AudioEvent::BossDeath => (self.boss_death.as_ref(), None),
            AudioEvent::BladeSlash => (self.blade_slash.as_ref(), None),
            AudioEvent::FireBlast => (self.fire_blast.as_ref(), None),
            AudioEvent::LaserBeam => (self.laser_beam.as_ref(), None),
            AudioEvent::ArcaneScepter => (self.arcane_scepter.as_ref(), None),
            AudioEvent::LightningStrike => (self.lightning_strike.as_ref(), None),
            AudioEvent::IceFreeze => (self.ice_freeze.as_ref(), None),
            AudioEvent::RocketSwarm => (self.rocket_swarm.as_ref(), None),
            AudioEvent::SummonMob => (self.summon_mob.as_ref(), None),
            AudioEvent::AltarBuild => (self.altar_build.as_ref(), None),
            AudioEvent::UpgradeGrade => (self.upgrade_grade.as_ref(), None),
            AudioEvent::UiClick => (self.ui_click.as_ref(), None),
            AudioEvent::BookOpen => (self.book_open.as_ref(), None),
            AudioEvent::BookClose => (self.book_close.as_ref(), None),
            AudioEvent::ObeliskActivate => (self.obelisk_activate.as_ref(), None),
            key => {
                let index = key as usize - VELVET;
                let [a, b] = &self.atelier[index];
                if a.is_none() && b.is_none() {
                    // Legacy material if present. Re-enter through its own lane:
                    // two missing files must not stack one generic fallback.
                    return SCORE[index].fallback.is_some_and(|cue| self.trigger(cue));
                }
                (a.as_ref(), b.as_ref())
            }
        };
        // Missing optional take? Use its pair; do not reserve a silent voice.
        let Some(primary) = first.or(second) else { return false };
        let Some(take) = self.foley.borrow_mut().admit(
            event, macroquad::time::get_time(), self.sfx_volume,
        ) else { return false };
        let sound = if take.alternate { second.unwrap_or(primary) } else { primary };
        play_sound(sound, PlaySoundParams { looped: false, volume: take.gain });
        true
    }

    pub fn process_events(&self, events: impl Iterator<Item = AudioEvent>) -> usize {
        if self.is_muted { return 0; }
        // At most one start per identity. Stable triage means a late
        // warning cannot lose its slot to dozens of arrivals from one wave.
        let mut seen = [false; AudioEvent::ALL.len()];
        let mut pending = [AudioEvent::BossHit; AudioEvent::ALL.len()];
        let mut length = 0;
        for event in events {
            if !std::mem::replace(&mut seen[event as usize], true) {
                pending[length] = event;
                length += 1;
            }
        }
        let mut started = 0;
        for priority in 0..=3 {
            for &event in &pending[..length] {
                if rank(event) == priority && self.trigger(event) {
                    started += 1;
                }
            }
        }
        started
    }
}

// Kept here alongside the other loader literals so the resource validator
// and Windows packager see every file. No runtime filename formatting.
const VELVET: usize = AudioEvent::ObeliskActivate as usize + 1;
struct Row {
    event: AudioEvent,
    primary: &'static str,
    alternate: Option<&'static str>,
    ms: u16,
    priority: u8,
    gain: f32,
    fallback: Option<AudioEvent>,
}

fn row(event: AudioEvent) -> Option<&'static Row> {
    let i = (event as usize).checked_sub(VELVET)?;
    let item = &SCORE[i];
    debug_assert_eq!(event, item.event);
    Some(item)
}

fn rank(event: AudioEvent) -> u8 {
    use AudioEvent::*;
    match event {
        BladeSlash | FireBlast | LaserBeam | ArcaneScepter | LightningStrike | IceFreeze | RocketSwarm => 2,
        SummonMob | AltarBuild | UpgradeGrade => 1,
        _ => row(event).map_or(0, |r| r.priority),
    }
}

const SCORE: &[Row; AudioEvent::ALL.len() - VELVET] = {
    use AudioEvent::*;
    &[
        Row { event: WindBlade, primary: "assets/audio/atelier_wind_blade.wav", alternate: Some("assets/audio/atelier_wind_blade_b.wav"),
              ms: 206, priority: 2, gain: 0.440, fallback: Some(BladeSlash) },
        Row { event: BladeSquall, primary: "assets/audio/atelier_blade_squall.wav", alternate: Some("assets/audio/atelier_blade_squall_b.wav"),
              ms: 283, priority: 3, gain: 0.295, fallback: Some(BladeSlash) },
        Row { event: FireAura, primary: "assets/audio/atelier_fire_aura.wav", alternate: Some("assets/audio/atelier_fire_aura_b.wav"),
              ms: 186, priority: 2, gain: 0.440, fallback: Some(FireBlast) },
        Row { event: NetherBlaze, primary: "assets/audio/atelier_nether_blaze.wav", alternate: Some("assets/audio/atelier_nether_blaze_b.wav"),
              ms: 268, priority: 3, gain: 0.295, fallback: Some(FireBlast) },
        Row { event: CastArcaneScepter, primary: "assets/audio/atelier_arcane_scepter.wav", alternate: Some("assets/audio/atelier_arcane_scepter_b.wav"),
              ms: 158, priority: 2, gain: 0.400, fallback: Some(ArcaneScepter) },
        Row { event: DeathRay, primary: "assets/audio/atelier_death_ray.wav", alternate: Some("assets/audio/atelier_death_ray_b.wav"),
              ms: 296, priority: 1, gain: 0.500, fallback: Some(LaserBeam) },
        Row { event: HolyHammer, primary: "assets/audio/atelier_holy_hammer.wav", alternate: Some("assets/audio/atelier_holy_hammer_b.wav"),
              ms: 202, priority: 3, gain: 0.295, fallback: Some(ArcaneScepter) },
        Row { event: LightBastion, primary: "assets/audio/atelier_light_bastion.wav", alternate: Some("assets/audio/atelier_light_bastion_b.wav"),
              ms: 310, priority: 3, gain: 0.295, fallback: Some(ArcaneScepter) },
        Row { event: IceShards, primary: "assets/audio/atelier_ice_shards.wav", alternate: Some("assets/audio/atelier_ice_shards_b.wav"),
              ms: 183, priority: 2, gain: 0.400, fallback: Some(IceFreeze) },
        Row { event: BlizzardStorm, primary: "assets/audio/atelier_blizzard_storm.wav", alternate: Some("assets/audio/atelier_blizzard_storm_b.wav"),
              ms: 337, priority: 1, gain: 0.500, fallback: Some(IceFreeze) },
        Row { event: PoisonOrbs, primary: "assets/audio/atelier_poison_orbs.wav", alternate: Some("assets/audio/atelier_poison_orbs_b.wav"),
              ms: 241, priority: 2, gain: 0.440, fallback: Some(FireBlast) },
        Row { event: ToxicPestilence, primary: "assets/audio/atelier_toxic_pestilence.wav", alternate: None,
              ms: 313, priority: 1, gain: 0.500, fallback: Some(FireBlast) },
        Row { event: ExecutionerAxe, primary: "assets/audio/atelier_executioner_axe.wav", alternate: Some("assets/audio/atelier_executioner_axe_b.wav"),
              ms: 225, priority: 2, gain: 0.440, fallback: Some(BladeSlash) },
        Row { event: WhirlwindCleaver, primary: "assets/audio/atelier_whirlwind_cleaver.wav", alternate: Some("assets/audio/atelier_whirlwind_cleaver_b.wav"),
              ms: 278, priority: 1, gain: 0.500, fallback: Some(BladeSlash) },
        Row { event: CelestialBow, primary: "assets/audio/atelier_celestial_bow.wav", alternate: Some("assets/audio/atelier_celestial_bow_b.wav"),
              ms: 187, priority: 2, gain: 0.400, fallback: Some(ArcaneScepter) },
        Row { event: StarfallBarrage, primary: "assets/audio/atelier_starfall_barrage.wav", alternate: Some("assets/audio/atelier_starfall_barrage_b.wav"),
              ms: 277, priority: 1, gain: 0.500, fallback: Some(ArcaneScepter) },
        Row { event: ThunderOrb, primary: "assets/audio/atelier_thunder_orb.wav", alternate: Some("assets/audio/atelier_thunder_orb_b.wav"),
              ms: 221, priority: 2, gain: 0.440, fallback: Some(LightningStrike) },
        Row { event: ThunderstormWrath, primary: "assets/audio/atelier_thunderstorm_wrath.wav", alternate: None,
              ms: 347, priority: 1, gain: 0.500, fallback: Some(LightningStrike) },
        Row { event: BloodDaggers, primary: "assets/audio/atelier_blood_daggers.wav", alternate: Some("assets/audio/atelier_blood_daggers_b.wav"),
              ms: 160, priority: 2, gain: 0.440, fallback: Some(BladeSlash) },
        Row { event: BloodHarvest, primary: "assets/audio/atelier_blood_harvest.wav", alternate: Some("assets/audio/atelier_blood_harvest_b.wav"),
              ms: 249, priority: 1, gain: 0.500, fallback: Some(BladeSlash) },
        Row { event: SingularityOrb, primary: "assets/audio/atelier_singularity_orb.wav", alternate: Some("assets/audio/atelier_singularity_orb_b.wav"),
              ms: 276, priority: 2, gain: 0.440, fallback: Some(LightningStrike) },
        Row { event: EventHorizon, primary: "assets/audio/atelier_event_horizon.wav", alternate: None,
              ms: 376, priority: 1, gain: 0.500, fallback: Some(LightningStrike) },
        Row { event: ChainFrost, primary: "assets/audio/atelier_chain_frost.wav", alternate: Some("assets/audio/atelier_chain_frost_b.wav"),
              ms: 225, priority: 2, gain: 0.440, fallback: Some(IceFreeze) },
        Row { event: AbsoluteZero, primary: "assets/audio/atelier_absolute_zero.wav", alternate: Some("assets/audio/atelier_absolute_zero_b.wav"),
              ms: 295, priority: 1, gain: 0.500, fallback: Some(IceFreeze) },
        Row { event: BrimstoneRay, primary: "assets/audio/atelier_brimstone_ray.wav", alternate: Some("assets/audio/atelier_brimstone_ray_b.wav"),
              ms: 218, priority: 2, gain: 0.440, fallback: Some(LaserBeam) },
        Row { event: InfernalCataclysm, primary: "assets/audio/atelier_infernal_cataclysm.wav", alternate: None,
              ms: 297, priority: 1, gain: 0.500, fallback: Some(LaserBeam) },
        Row { event: MissileSwarm, primary: "assets/audio/atelier_missile_swarm.wav", alternate: Some("assets/audio/atelier_missile_swarm_b.wav"),
              ms: 249, priority: 2, gain: 0.440, fallback: Some(RocketSwarm) },
        Row { event: DoomsdayBarrage, primary: "assets/audio/atelier_doomsday_barrage.wav", alternate: None,
              ms: 318, priority: 1, gain: 0.500, fallback: Some(RocketSwarm) },
        Row { event: ChainLightning, primary: "assets/audio/atelier_chain_lightning.wav", alternate: Some("assets/audio/atelier_chain_lightning_b.wav"),
              ms: 161, priority: 2, gain: 0.440, fallback: Some(LightningStrike) },
        Row { event: StormGodWrath, primary: "assets/audio/atelier_storm_god_wrath.wav", alternate: Some("assets/audio/atelier_storm_god_wrath_b.wav"),
              ms: 245, priority: 1, gain: 0.500, fallback: Some(LightningStrike) },
        Row { event: DivineBell, primary: "assets/audio/atelier_divine_bell.wav", alternate: Some("assets/audio/atelier_divine_bell_b.wav"),
              ms: 365, priority: 2, gain: 0.400, fallback: Some(BladeSlash) },
        Row { event: CathedralAura, primary: "assets/audio/atelier_cathedral_aura.wav", alternate: None,
              ms: 475, priority: 1, gain: 0.460, fallback: Some(BladeSlash) },
        Row { event: SoulPhantoms, primary: "assets/audio/atelier_soul_phantoms.wav", alternate: Some("assets/audio/atelier_soul_phantoms_b.wav"),
              ms: 255, priority: 2, gain: 0.440, fallback: Some(ArcaneScepter) },
        Row { event: BansheeWail, primary: "assets/audio/atelier_banshee_wail.wav", alternate: None,
              ms: 304, priority: 1, gain: 0.500, fallback: Some(ArcaneScepter) },
        Row { event: AegisOrbiters, primary: "assets/audio/atelier_aegis_orbiters.wav", alternate: Some("assets/audio/atelier_aegis_orbiters_b.wav"),
              ms: 178, priority: 3, gain: 0.255, fallback: Some(BladeSlash) },
        Row { event: InvincibleBastion, primary: "assets/audio/atelier_invincible_bastion.wav", alternate: Some("assets/audio/atelier_invincible_bastion_b.wav"),
              ms: 307, priority: 3, gain: 0.295, fallback: Some(BladeSlash) },
        Row { event: FallingLuminary, primary: "assets/audio/atelier_falling_luminary.wav", alternate: Some("assets/audio/atelier_falling_luminary_b.wav"),
              ms: 257, priority: 2, gain: 0.440, fallback: Some(FireBlast) },
        Row { event: ArmageddonStorm, primary: "assets/audio/atelier_armageddon_storm.wav", alternate: None,
              ms: 355, priority: 1, gain: 0.500, fallback: Some(FireBlast) },
        Row { event: VoidRift, primary: "assets/audio/atelier_void_rift.wav", alternate: Some("assets/audio/atelier_void_rift_b.wav"),
              ms: 220, priority: 2, gain: 0.440, fallback: Some(LaserBeam) },
        Row { event: SingularityCollapse, primary: "assets/audio/atelier_singularity_collapse.wav", alternate: None,
              ms: 309, priority: 1, gain: 0.500, fallback: Some(LaserBeam) },
        Row { event: SacredScriptures, primary: "assets/audio/atelier_sacred_scriptures.wav", alternate: Some("assets/audio/atelier_sacred_scriptures_b.wav"),
              ms: 222, priority: 3, gain: 0.295, fallback: Some(ArcaneScepter) },
        Row { event: InfernalLiturgy, primary: "assets/audio/atelier_infernal_liturgy.wav", alternate: Some("assets/audio/atelier_infernal_liturgy_b.wav"),
              ms: 265, priority: 3, gain: 0.295, fallback: Some(ArcaneScepter) },
        Row { event: FaithBoomerang, primary: "assets/audio/atelier_faith_boomerang.wav", alternate: Some("assets/audio/atelier_faith_boomerang_b.wav"),
              ms: 214, priority: 2, gain: 0.440, fallback: Some(BladeSlash) },
        Row { event: HeavenlyJudgment, primary: "assets/audio/atelier_heavenly_judgment.wav", alternate: None,
              ms: 298, priority: 1, gain: 0.500, fallback: Some(BladeSlash) },
        Row { event: CursedChalice, primary: "assets/audio/atelier_cursed_chalice.wav", alternate: Some("assets/audio/atelier_cursed_chalice_b.wav"),
              ms: 271, priority: 2, gain: 0.440, fallback: Some(FireBlast) },
        Row { event: BloodDeluge, primary: "assets/audio/atelier_blood_deluge.wav", alternate: None,
              ms: 359, priority: 1, gain: 0.500, fallback: Some(FireBlast) },
        Row { event: VampiricAura, primary: "assets/audio/atelier_vampiric_aura.wav", alternate: Some("assets/audio/atelier_vampiric_aura_b.wav"),
              ms: 218, priority: 2, gain: 0.440, fallback: Some(ArcaneScepter) },
        Row { event: SoulFeast, primary: "assets/audio/atelier_soul_feast.wav", alternate: Some("assets/audio/atelier_soul_feast_b.wav"),
              ms: 342, priority: 1, gain: 0.500, fallback: Some(ArcaneScepter) },
        Row { event: RunicPrism, primary: "assets/audio/atelier_runic_prism.wav", alternate: Some("assets/audio/atelier_runic_prism_b.wav"),
              ms: 155, priority: 2, gain: 0.440, fallback: Some(LaserBeam) },
        Row { event: SpatialShatter, primary: "assets/audio/atelier_spatial_shatter.wav", alternate: None,
              ms: 267, priority: 1, gain: 0.500, fallback: Some(LaserBeam) },
        Row { event: AbyssalBeam, primary: "assets/audio/atelier_abyssal_beam.wav", alternate: Some("assets/audio/atelier_abyssal_beam_b.wav"),
              ms: 261, priority: 2, gain: 0.440, fallback: Some(LaserBeam) },
        Row { event: ApocalypseCascade, primary: "assets/audio/atelier_apocalypse_cascade.wav", alternate: None,
              ms: 356, priority: 1, gain: 0.500, fallback: Some(LaserBeam) },
        Row { event: ChronoStasis, primary: "assets/audio/atelier_chrono_stasis.wav", alternate: Some("assets/audio/atelier_chrono_stasis_b.wav"),
              ms: 224, priority: 2, gain: 0.440, fallback: Some(IceFreeze) },
        Row { event: InfiniteDilation, primary: "assets/audio/atelier_infinite_dilation.wav", alternate: None,
              ms: 341, priority: 1, gain: 0.500, fallback: Some(IceFreeze) },
        Row { event: AstralCloak, primary: "assets/audio/atelier_astral_cloak.wav", alternate: None,
              ms: 221, priority: 1, gain: 0.500, fallback: None },
        Row { event: BloodEmperorShroud, primary: "assets/audio/atelier_blood_emperor_shroud.wav", alternate: None,
              ms: 339, priority: 1, gain: 0.500, fallback: None },
        Row { event: Meditation, primary: "assets/audio/atelier_meditation.wav", alternate: None,
              ms: 390, priority: 1, gain: 0.500, fallback: None },
        Row { event: MeditationEnd, primary: "assets/audio/atelier_meditation_end.wav", alternate: Some("assets/audio/atelier_meditation_end_b.wav"),
              ms: 150, priority: 3, gain: 0.212, fallback: None },
        Row { event: LinkContact, primary: "assets/audio/atelier_link_contact.wav", alternate: Some("assets/audio/atelier_link_contact_b.wav"),
              ms: 182, priority: 3, gain: 0.295, fallback: None },
        Row { event: ReviveStart, primary: "assets/audio/atelier_revive_start.wav", alternate: None,
              ms: 330, priority: 0, gain: 0.610, fallback: None },
        Row { event: ReviveBreak, primary: "assets/audio/atelier_revive_break.wav", alternate: None,
              ms: 205, priority: 0, gain: 0.610, fallback: None },
        Row { event: ReviveDone, primary: "assets/audio/atelier_revive_done.wav", alternate: None,
              ms: 488, priority: 0, gain: 0.610, fallback: None },
        Row { event: Barrier, primary: "assets/audio/atelier_barrier.wav", alternate: None,
              ms: 211, priority: 0, gain: 0.610, fallback: None },
        Row { event: Parry, primary: "assets/audio/atelier_parry.wav", alternate: Some("assets/audio/atelier_parry_b.wav"),
              ms: 187, priority: 3, gain: 0.295, fallback: None },
        Row { event: ChainJump, primary: "assets/audio/atelier_chain_jump.wav", alternate: Some("assets/audio/atelier_chain_jump_b.wav"),
              ms: 178, priority: 3, gain: 0.295, fallback: Some(LightningStrike) },
        Row { event: Mortar, primary: "assets/audio/atelier_mortar.wav", alternate: Some("assets/audio/atelier_mortar_b.wav"),
              ms: 243, priority: 3, gain: 0.295, fallback: Some(FireBlast) },
        Row { event: Ember, primary: "assets/audio/atelier_ember.wav", alternate: Some("assets/audio/atelier_ember_b.wav"),
              ms: 179, priority: 3, gain: 0.295, fallback: None },
        Row { event: HarvestSoul, primary: "assets/audio/atelier_harvest_soul.wav", alternate: Some("assets/audio/atelier_harvest_soul_b.wav"),
              ms: 258, priority: 3, gain: 0.295, fallback: None },
        Row { event: Phylactery, primary: "assets/audio/atelier_phylactery.wav", alternate: None,
              ms: 425, priority: 0, gain: 0.610, fallback: None },
        Row { event: Spores, primary: "assets/audio/atelier_spores.wav", alternate: Some("assets/audio/atelier_spores_b.wav"),
              ms: 221, priority: 3, gain: 0.295, fallback: None },
        Row { event: Evolve, primary: "assets/audio/atelier_evolve.wav", alternate: None,
              ms: 429, priority: 0, gain: 0.610, fallback: Some(BossLevelUp) },
        Row { event: Wall, primary: "assets/audio/atelier_wall.wav", alternate: None,
              ms: 269, priority: 1, gain: 0.500, fallback: Some(AltarBuild) },
        Row { event: Fury, primary: "assets/audio/atelier_fury.wav", alternate: None,
              ms: 271, priority: 1, gain: 0.500, fallback: Some(UpgradeGrade) },
        Row { event: Carapace, primary: "assets/audio/atelier_carapace.wav", alternate: None,
              ms: 303, priority: 1, gain: 0.500, fallback: Some(UpgradeGrade) },
        Row { event: Plague, primary: "assets/audio/atelier_plague.wav", alternate: None,
              ms: 251, priority: 1, gain: 0.500, fallback: Some(UpgradeGrade) },
        Row { event: AltarWave, primary: "assets/audio/atelier_altar_wave.wav", alternate: Some("assets/audio/atelier_altar_wave_b.wav"),
              ms: 127, priority: 3, gain: 0.212, fallback: None },
        Row { event: AltarMend, primary: "assets/audio/atelier_altar_mend.wav", alternate: Some("assets/audio/atelier_altar_mend_b.wav"),
              ms: 209, priority: 3, gain: 0.212, fallback: None },
        Row { event: AltarBreak, primary: "assets/audio/atelier_altar_break.wav", alternate: None,
              ms: 319, priority: 1, gain: 0.500, fallback: None },
        Row { event: RiftBreach, primary: "assets/audio/atelier_rift_breach.wav", alternate: None,
              ms: 471, priority: 0, gain: 0.610, fallback: None },
        Row { event: RiftClose, primary: "assets/audio/atelier_rift_close.wav", alternate: None,
              ms: 467, priority: 0, gain: 0.610, fallback: None },
        Row { event: Volley03, primary: "assets/audio/atelier_volley03.wav", alternate: Some("assets/audio/atelier_volley03_b.wav"),
              ms: 130, priority: 3, gain: 0.205, fallback: None },
        Row { event: Volley07, primary: "assets/audio/atelier_volley07.wav", alternate: Some("assets/audio/atelier_volley07_b.wav"),
              ms: 175, priority: 3, gain: 0.245, fallback: None },
        Row { event: Volley08, primary: "assets/audio/atelier_volley08.wav", alternate: Some("assets/audio/atelier_volley08_b.wav"),
              ms: 220, priority: 3, gain: 0.245, fallback: None },
        Row { event: Volley11, primary: "assets/audio/atelier_volley11.wav", alternate: Some("assets/audio/atelier_volley11_b.wav"),
              ms: 190, priority: 3, gain: 0.245, fallback: None },
        Row { event: Volley15, primary: "assets/audio/atelier_volley15.wav", alternate: Some("assets/audio/atelier_volley15_b.wav"),
              ms: 208, priority: 3, gain: 0.245, fallback: None },
        Row { event: Volley16, primary: "assets/audio/atelier_volley16.wav", alternate: Some("assets/audio/atelier_volley16_b.wav"),
              ms: 263, priority: 3, gain: 0.245, fallback: None },
        Row { event: Kamikaze05, primary: "assets/audio/atelier_kamikaze05.wav", alternate: None,
              ms: 302, priority: 1, gain: 0.500, fallback: Some(FireBlast) },
        Row { event: HoleWarn, primary: "assets/audio/atelier_hole_warn.wav", alternate: None,
              ms: 435, priority: 0, gain: 0.610, fallback: None },
        Row { event: HoleLive, primary: "assets/audio/atelier_hole_live.wav", alternate: None,
              ms: 367, priority: 0, gain: 0.610, fallback: None },
        Row { event: Twins, primary: "assets/audio/atelier_twins.wav", alternate: None,
              ms: 256, priority: 1, gain: 0.500, fallback: None },
        Row { event: Absorb, primary: "assets/audio/atelier_absorb.wav", alternate: None,
              ms: 295, priority: 1, gain: 0.500, fallback: None },
        Row { event: Nova, primary: "assets/audio/atelier_nova.wav", alternate: None,
              ms: 317, priority: 1, gain: 0.500, fallback: None },
        Row { event: Echo, primary: "assets/audio/atelier_echo.wav", alternate: Some("assets/audio/atelier_echo_b.wav"),
              ms: 142, priority: 3, gain: 0.205, fallback: None },
        Row { event: Magma, primary: "assets/audio/atelier_magma.wav", alternate: None,
              ms: 279, priority: 1, gain: 0.500, fallback: None },
        Row { event: Cage, primary: "assets/audio/atelier_cage.wav", alternate: None,
              ms: 325, priority: 0, gain: 0.610, fallback: None },
        Row { event: BurningShell, primary: "assets/audio/atelier_burning_shell.wav", alternate: None,
              ms: 272, priority: 1, gain: 0.500, fallback: None },
        Row { event: Meteor, primary: "assets/audio/atelier_meteor.wav", alternate: None,
              ms: 438, priority: 0, gain: 0.610, fallback: None },
        Row { event: HeroRage, primary: "assets/audio/atelier_hero_rage.wav", alternate: None,
              ms: 292, priority: 1, gain: 0.500, fallback: None },
        Row { event: Call01, primary: "assets/audio/atelier_call01.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call02, primary: "assets/audio/atelier_call02.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call03, primary: "assets/audio/atelier_call03.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call04, primary: "assets/audio/atelier_call04.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call05, primary: "assets/audio/atelier_call05.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call06, primary: "assets/audio/atelier_call06.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call07, primary: "assets/audio/atelier_call07.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call08, primary: "assets/audio/atelier_call08.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call09, primary: "assets/audio/atelier_call09.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call10, primary: "assets/audio/atelier_call10.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call11, primary: "assets/audio/atelier_call11.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call12, primary: "assets/audio/atelier_call12.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call13, primary: "assets/audio/atelier_call13.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call14, primary: "assets/audio/atelier_call14.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call15, primary: "assets/audio/atelier_call15.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call16, primary: "assets/audio/atelier_call16.wav", alternate: None,
              ms: 296, priority: 1, gain: 0.545, fallback: Some(SummonMob) },
        Row { event: Call17, primary: "assets/audio/atelier_call17.wav", alternate: None,
              ms: 422, priority: 0, gain: 0.655, fallback: Some(SummonMob) },
        Row { event: Call18, primary: "assets/audio/atelier_call18.wav", alternate: None,
              ms: 422, priority: 0, gain: 0.655, fallback: Some(SummonMob) },
        Row { event: Build01, primary: "assets/audio/atelier_build01.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build02, primary: "assets/audio/atelier_build02.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build03, primary: "assets/audio/atelier_build03.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build04, primary: "assets/audio/atelier_build04.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build05, primary: "assets/audio/atelier_build05.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build06, primary: "assets/audio/atelier_build06.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build07, primary: "assets/audio/atelier_build07.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build08, primary: "assets/audio/atelier_build08.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build09, primary: "assets/audio/atelier_build09.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build10, primary: "assets/audio/atelier_build10.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build11, primary: "assets/audio/atelier_build11.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build12, primary: "assets/audio/atelier_build12.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build13, primary: "assets/audio/atelier_build13.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build14, primary: "assets/audio/atelier_build14.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build15, primary: "assets/audio/atelier_build15.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
        Row { event: Build16, primary: "assets/audio/atelier_build16.wav", alternate: None,
              ms: 373, priority: 1, gain: 0.595, fallback: Some(AltarBuild) },
    ]
};

#[cfg(test)]
mod atelier_tests {
    use super::*;
    #[test]
    fn all_events_are_indexed_once_and_recover_only_to_velvet() {
        let mut names = std::collections::HashSet::new();
        for (i, &event) in AudioEvent::ALL.iter().enumerate() {
            assert_eq!(event as usize, i);
            if let Some(item) = row(event) {
                assert_eq!(item.event, event);
                assert!(item.fallback.is_none_or(|old| (old as usize) < VELVET));
                assert!(item.priority <= 3);
                assert!(names.insert(item.primary));
                if let Some(alt) = item.alternate { assert!(names.insert(alt)); }
            }
        }
        assert_eq!(names.len(), 189);
    }
}
