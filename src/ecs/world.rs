use macroquad::prelude::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::OnceLock;
use crate::core::random::{Pcg32, game_rng_state, with_game_rng};
use crate::core::spatial_grid::SpatialGrid;
use crate::core::time::MatchRules;
use crate::ecs::components::combat::{DamagePacket, DamageType, Faction, Health, Resistances, StatusEffects};
use crate::ecs::components::inventory::{BossInventory, DamageSourceKind, WeaponType};

#[derive(Clone, Debug)]
pub struct MobEntity {
    pub id: usize,
    /// Boss player this Director squad was spawned to pursue; altar mobs use None.
    pub target_boss_id: Option<u8>,
    pub pos: Vec2,
    pub vel: Vec2,
    pub speed: f32,
    pub health: Health,
    pub resistances: Resistances,
    pub status: StatusEffects,
    pub damage: f32,
    pub tier: u8,
    pub radius: f32,
    pub is_undead: bool,
    pub is_elite: bool,
    pub knockback_immune: bool,
    pub knockback_vel: Vec2,
    pub attack_timer: f32,
    pub is_hero: bool,
    pub hero_enrage_timer: f32,
    pub hero_skill_timers: [f32; 4],
    pub attack_count: u32,
    pub has_duplicated: bool,
    pub owner_hero_id: Option<usize>,
    pub last_hit_boss_id: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct BlackHoleEntity {
    pub id: usize,
    pub owner_id: usize,
    pub center_pos: Vec2,
    pub radius: f32,
    pub orbit_angle: f32,
    pub orbit_dist: f32,
    pub orbit_speed: f32,
    pub duration: f32,
    pub is_active: bool,
    pub spin_angle: f32,
}

impl MobEntity {
    #[inline]
    pub fn is_ranged(&self) -> bool {
        crate::content::mobs::is_ranged_tier(self.tier)
    }

    #[cfg(test)]
    pub fn new_test(id: usize, pos: Vec2, tier: u8) -> Self {
        Self {
            id,
            target_boss_id: None,
            pos,
            vel: Vec2::ZERO,
            speed: 100.0,
            health: Health::new(100.0),
            resistances: Resistances::default(),
            status: StatusEffects::default(),
            damage: 10.0,
            tier,
            radius: 12.0,
            is_undead: false,
            is_elite: false,
            knockback_immune: false,
            knockback_vel: Vec2::ZERO,
            attack_timer: 0.0,
            is_hero: false,
            hero_enrage_timer: 0.0,
            hero_skill_timers: [0.0; 4],
            attack_count: 0,
            has_duplicated: false,
            owner_hero_id: None,
            last_hit_boss_id: None,
        }
    }
}

pub const MAX_DIRECTOR_GRADE: u32 = 30;

#[derive(Clone, Debug)]
pub struct ProjectileEntity {
    pub id: usize,
    pub pos: Vec2,
    pub prev_pos: Vec2,
    pub vel: Vec2,
    pub damage: f32,
    pub damage_type: DamageType,
    pub armor_penetration: f32,
    pub lifetime: f32,
    pub radius: f32,
    pub pierce: u8,
    pub faction: Faction,
    pub owner_boss_id: Option<u8>,
    pub source_weapon: Option<WeaponType>,
    pub homing_strength: f32,
}

#[derive(Clone, Debug)]
pub struct SoulGemEntity {
    pub id: usize,
    pub pos: Vec2,
    pub xp_value: f32,
    pub is_magnet: bool, // Спец-предмет "Магнит", притягивающий весь опыт
}

#[derive(Clone, Debug)]
pub struct StructureEntity {
    pub id: usize,
    pub pos: Vec2,
    pub health: Health,
    pub resistances: Resistances,
    pub faction: Faction,
    pub radius: f32,
    pub structure_type: u8,
    pub pulse_timer: f32,
    pub spawn_timer: f32,
    pub lifetime: f32,
    pub max_lifetime: f32,
    pub is_active: bool,
    pub state_timer: f32,
}

#[derive(Clone, Debug)]
pub struct AcidPoolEntity {
    pub pos: Vec2,
    pub radius: f32,
    pub lifetime: f32,
    pub dps: f32,
    pub corrosive: bool, // Снимает ли броню
    pub is_director_source: bool, // Принадлежит ли Директору (дамажит босса, а не мобов игрока!)
    pub owner_boss_id: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct FloatingTextEntity {
    pub pos: Vec2,
    pub vel: Vec2,
    pub text: String,
    pub color: Color,
    pub lifetime: f32,
    pub scale: f32,
}

#[derive(Clone, Debug)]
pub struct ParticleEntity {
    pub pos: Vec2,
    pub vel: Vec2,
    pub color: Color,
    pub radius: f32,
    pub lifetime: f32,
    pub max_lifetime: f32,
}

#[derive(Clone, Debug)]
pub struct MoveClickEffect {
    pub pos: Vec2,
    pub timer: f32,
    pub duration: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioEvent {
    BossHit,
    BossDash,
    BossLevelUp,
    BossDeath,
    BladeSlash,
    FireBlast,
    LaserBeam,
    ArcaneScepter,
    LightningStrike,
    IceFreeze,
    RocketSwarm,
    SummonMob,
    AltarBuild,
    UpgradeGrade,
    UiClick,
    BookOpen,
    BookClose,
    ObeliskActivate,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct DirectorState {
    pub id: u8,
    pub points: f32,
    pub income_rate: f32, // Очков каждые 2 секунды
    pub total_points_spent: f32,
    pub income_timer: f32,
    pub squad_cooldowns: [f32; 16],
    pub altar_cooldown: f32,
    pub altar_max_cooldown: f32,
    /// Independent placement cooldowns for tier 2..=16 altars (tier 1 keeps legacy fields).
    pub altar_tier_cooldowns: [f32; 15],
    pub wall_cooldown: f32,
    pub wall_max_cooldown: f32,
    /// Время с момента последнего призыва отряда. Даёт Директору сенсор темпа.
    pub time_since_last_spawn: f32,
    pub total_mobs_spawned: usize,
    pub mob_page: u8,           // 0 = Тиры 1-8 (Базовая Орда), 1 = Тиры 9-16 (Высший Легион), 2 = Герои
    pub grade_fury: u32,        // [F] Ярость: +12% урон, +6% скорость (u32: никогда не переполняется при 255+)
    pub grade_carapace: u32,    // [G] Панцирь: +2.5 броня, +5% физ. рез
    pub grade_pestilence: u32,  // [H] Чумные споры: отравление босса атаками мобов (ближними и дальними) + ядовитая миазма вокруг Алтарей
    #[serde(default)]
    pub hero_cooldown: f32,
    #[serde(default = "default_hero_max_cd")]
    pub hero_max_cooldown: f32,
}

fn default_hero_max_cd() -> f32 {
    60.0
}

impl DirectorState {
    pub fn new(id: u8) -> Self {
        Self {
            id,
            points: 30.0,
            income_rate: 8.0,
            total_points_spent: 0.0,
            income_timer: 0.0,
            squad_cooldowns: [0.0; 16],
            altar_cooldown: 0.0,
            altar_max_cooldown: crate::content::structures::altar_cooldown(1),
            altar_tier_cooldowns: [0.0; 15],
            wall_cooldown: 0.0,
            wall_max_cooldown: 2.0, // 2 секунды кулдаун на постройку Стены-Баррикады
            time_since_last_spawn: 10.0,
            total_mobs_spawned: 0,
            mob_page: 0,
            grade_fury: 0,
            grade_carapace: 0,
            grade_pestilence: 0,
            hero_cooldown: 0.0,
            hero_max_cooldown: 60.0,
        }
    }

    pub fn spend_points(&mut self, cost: f32) -> bool {
        if self.points >= cost {
            self.points -= cost;
            self.total_points_spent += cost;
            // Spend to Grow: сбалансированная формула прироста дохода (+2% от стоимости покупки)
            self.income_rate += cost * 0.02;
            true
        } else {
            false
        }
    }

    pub fn altar_cooldown_for_tier(&self, tier: u8) -> f32 {
        if tier <= 1 {
            self.altar_cooldown
        } else {
            self.altar_tier_cooldowns[(tier.clamp(2, 16) - 2) as usize]
        }
    }

    pub fn set_altar_cooldown_for_tier(&mut self, tier: u8, seconds: f32) {
        if tier <= 1 {
            self.altar_cooldown = seconds;
            self.altar_max_cooldown = seconds;
        } else {
            self.altar_tier_cooldowns[(tier.clamp(2, 16) - 2) as usize] = seconds;
        }
    }
}

pub type PlayerId = u8;
pub const PRIMARY_BOSS_ID: PlayerId = 1;
pub const MAX_BOSSES: usize = 8;

pub fn valid_boss_id(id: PlayerId) -> bool {
    (PRIMARY_BOSS_ID..=MAX_BOSSES as PlayerId).contains(&id)
}

/// Runtime state of one Boss in the match roster.
#[derive(Clone, Debug)]
pub struct BossPlayerState {
    pub id: PlayerId,
    pub boss_pos: Vec2,
    pub boss_vel: Vec2,
    pub boss_facing: Vec2,
    pub boss_name: String,
    pub boss_skin: u8,
    pub boss_health: Health,
    pub boss_resistances: Resistances,
    pub boss_inventory: BossInventory,
    pub boss_dash_cooldown: f32,
    pub boss_invulnerable_timer: f32,
    pub boss_policy_think_ticks: u32,
    pub boss_policy_has_cached_action: bool,
    pub boss_policy_move_dir: Vec2,
    pub boss_policy_move_mag: f32,
    pub boss_policy_dash: bool,
    pub boss_policy_dash_dir: Vec2,
    pub boss_policy_rest: bool,
    pub boss_still_time: f32,
    pub boss_damage_taken_timer: f32,
    pub boss_mushroom_still_time: f32,
    pub boss_poison_timer: f32,
    pub boss_poison_dps: f32,
    pub blade_squall_angle: f32,
    pub light_bastion_angle: f32,
    pub death_ray_active: Option<(Vec2, Vec2, f32)>,
    pub revive_progress: f32,
    pub revive_target_id: Option<u8>,
    pub pending_level_ups: usize,
    pub pending_relic_choices: usize,
    pub human_controlled: bool,
    pub perk_offer_id: u64,
    pub level_up_options: Option<Vec<crate::ecs::components::inventory::PerkChoice>>,
    pub input_move_dir: Vec2,
    pub input_aim_dir: Vec2,
    pub input_dash_pressed: bool,
    /// Acknowledged by the host and consumed on the next simulation tick, including during reconnect.
    pub accepted_remote_dash: Option<crate::ecs::systems::tick::AcceptedRemoteDash>,
    pub waypoints: VecDeque<Vec2>,
}

impl BossPlayerState {
    pub(crate) fn queue_waypoint(&mut self, requested: Vec2, append: bool) -> Option<MoveClickEffect> {
        if !requested.is_finite() {
            return None;
        }
        let pos = requested.clamp(Vec2::splat(35.0), Vec2::new(crate::core::MAP_WIDTH - 35.0, crate::core::MAP_HEIGHT - 35.0));
        if !append {
            self.waypoints.clear();
        }
        self.waypoints.push_back(pos);
        Some(MoveClickEffect { pos, timer: 0.45, duration: 0.45 })
    }

    /// Reports applied HP loss to combat telemetry and the caller's match total.
    pub fn apply_damage(&mut self, amount: f32, damage_type: DamageType, source: DamageSourceKind) -> f32 {
        let was_full = self.boss_health.current == self.boss_health.max;
        let applied = self.boss_health.take_damage(amount);
        if applied > 0.0 {
            self.boss_inventory.record_damage_taken(applied, damage_type, source);
            if was_full && !self.boss_health.is_alive() {
                self.boss_inventory.damage_stats.full_health_lethal_hits += 1;
            }
            self.boss_damage_taken_timer = 3.0;
            self.boss_still_time = 0.0;
        }
        applied
    }

    pub fn apply_poison_hazard(&mut self, dps: f32, dt: f32) -> f32 {
        if self.boss_resistances.is_immune_to(DamageType::Poison) {
            return 0.0;
        }
        let resistance = self.boss_resistances.poison_res.clamp(-0.5, 0.85);
        self.apply_damage(dps * (1.0 - resistance) * dt, DamageType::Poison, DamageSourceKind::Hazard)
    }

    pub fn new(id: PlayerId, pos: Vec2, name: impl Into<String>, skin: u8) -> Self {
        Self::with_inventory(id, pos, name.into(), skin, BossInventory::new())
    }

    pub(crate) fn with_inventory(id: PlayerId, pos: Vec2, name: String, skin: u8, inventory: BossInventory) -> Self {
        Self {
            id,
            boss_pos: pos,
            boss_vel: Vec2::ZERO,
            boss_facing: Vec2::X,
            boss_name: name,
            boss_skin: skin,
            boss_health: Health::new(1200.0),
            boss_resistances: Resistances {
                flat_armor: 6.0,
                physical_res: 0.15,
                fire_res: 0.05,
                ice_res: 0.05,
                poison_res: 0.05,
                holy_res: 0.20,
            },
            boss_inventory: inventory,
            boss_dash_cooldown: 0.0,
            boss_invulnerable_timer: 0.0,
            boss_policy_think_ticks: 0,
            boss_policy_has_cached_action: false,
            boss_policy_move_dir: Vec2::ZERO,
            boss_policy_move_mag: 0.0,
            boss_policy_dash: false,
            boss_policy_dash_dir: Vec2::X,
            boss_policy_rest: false,
            boss_still_time: 0.0,
            boss_damage_taken_timer: 0.0,
            boss_mushroom_still_time: 0.0,
            boss_poison_timer: 0.0,
            boss_poison_dps: 0.0,
            blade_squall_angle: 0.0,
            light_bastion_angle: 0.0,
            death_ray_active: None,
            revive_progress: 0.0,
            revive_target_id: None,
            pending_level_ups: 0,
            pending_relic_choices: 0,
            human_controlled: false,
            perk_offer_id: 0,
            level_up_options: None,
            input_move_dir: Vec2::ZERO,
            input_aim_dir: Vec2::X,
            input_dash_pressed: false,
            accepted_remote_dash: None,
            waypoints: VecDeque::new(),
        }
    }
}

/// Packed iteration order is the primary Boss followed by players in join order.
/// A guest projection places its focused Boss first for the local presentation.
pub struct BossRoster(Vec<BossPlayerState>);

impl BossRoster {
    pub fn from_players(players: Vec<BossPlayerState>) -> Option<Self> {
        if players.is_empty() || players.len() > MAX_BOSSES {
            return None;
        }
        let mut seen = 0u16;
        for player in &players {
            if !valid_boss_id(player.id) {
                return None;
            }
            let bit = 1u16 << player.id;
            if seen & bit != 0 {
                return None;
            }
            seen |= bit;
        }
        Some(Self(players))
    }

    pub fn index_of(&self, id: PlayerId) -> Option<usize> {
        self.0.iter().position(|player| player.id == id)
    }

    pub fn iter(&self) -> std::slice::Iter<'_, BossPlayerState> {
        self.0.iter()
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, BossPlayerState> {
        self.0.iter_mut()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn others(&self) -> &[BossPlayerState] {
        &self.0[1..]
    }

    pub fn others_mut(&mut self) -> &mut [BossPlayerState] {
        &mut self.0[1..]
    }

    /// Retain the former ally traversal order for per-actor decisions and effects.
    pub fn other_indices(&self, actor: usize) -> impl Iterator<Item = usize> + use<> {
        (1..self.len()).map(move |slot| if slot == actor { 0 } else { slot })
    }

    pub fn others_in_context(&self, actor: usize) -> impl Iterator<Item = &BossPlayerState> {
        self.other_indices(actor).map(move |slot| &self[slot])
    }

    fn insert(&mut self, player: BossPlayerState) -> bool {
        if self.len() == MAX_BOSSES || !valid_boss_id(player.id) || self.index_of(player.id).is_some() {
            return false;
        }
        self.0.push(player);
        true
    }
}

impl std::ops::Index<usize> for BossRoster {
    type Output = BossPlayerState;

    fn index(&self, index: usize) -> &Self::Output {
        &self.0[index]
    }
}

impl std::ops::IndexMut<usize> for BossRoster {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.0[index]
    }
}

#[derive(Default)]
pub(crate) struct PresentationState {
    suppressed: bool,
    floating_texts: Vec<FloatingTextEntity>,
    particles: Vec<ParticleEntity>,
    lightning_arcs: Vec<LightningArc>,
    pub(crate) move_click_effects: Vec<MoveClickEffect>,
    screen_shake: f32,
    audio_events: Vec<AudioEvent>,
}

type LightningArc = (Vec2, Vec2, f32);

pub(crate) const LIGHTNING_ARC_LIFETIME: f32 = 0.22;
pub(crate) const DEATH_RAY_LIFETIME: f32 = 0.28;

impl PresentationState {
    pub fn add_floating_text(&mut self, pos: Vec2, text: String, color: Color, scale: f32) {
        if self.floating_texts.len() < 300 {
            self.floating_texts.push(FloatingTextEntity {
                pos: pos + Vec2::new(crate::core::visual_rand::gen_range(-10.0, 10.0), crate::core::visual_rand::gen_range(-10.0, 5.0)),
                vel: Vec2::new(crate::core::visual_rand::gen_range(-15.0, 15.0), -45.0),
                text,
                color,
                lifetime: 0.8,
                scale,
            });
        }
    }

    pub(crate) fn replace_replicated_arcs(&mut self, arcs: impl IntoIterator<Item = LightningArc>) {
        self.lightning_arcs.clear();
        self.lightning_arcs.extend(arcs);
    }

    pub fn visual_effects(&self) -> VisualEffects<'_> {
        VisualEffects {
            floating_texts: &self.floating_texts,
            particles: &self.particles,
            lightning_arcs: &self.lightning_arcs,
            move_click_effects: &self.move_click_effects,
            screen_shake: self.screen_shake,
        }
    }

    fn interactive() -> Self {
        Self { floating_texts: Vec::with_capacity(500), particles: Vec::with_capacity(2000), ..Self::default() }
    }

    pub(in crate::ecs) fn age_lightning_arcs(&mut self, dt: f32) {
        self.lightning_arcs.retain_mut(|(_, _, timer)| {
            *timer -= dt;
            *timer > 0.0
        });
    }

    pub(in crate::ecs) fn emit_particle(&mut self, event: ParticleEntity) {
        self.particles.push(event);
    }
}

/// Reusable storage owned by the simulation. Its contents are valid only in
/// the phase that fills them and never belong to a render frame or snapshot.
pub(in crate::ecs) struct TickScratch {
    pub prev_mob_positions: Vec<Vec2>,
    pub homing_mobs: Vec<usize>,
    pub divinity_mobs: Vec<usize>,
    pub combat: crate::ecs::systems::combat::CombatScratch,
    pub skills: crate::ecs::systems::skills::SkillScratch,
    pub damage_drains: Vec<QueuedDamageDrain>,
}

/// One cast's consecutive packets in the tick-local damage queue.
pub(in crate::ecs) struct QueuedDamageDrain {
    pub packets: std::ops::Range<usize>,
    pub owner: PlayerId,
    pub ratio: f32,
    pub cap: f32,
    pub healing: f32,
}

impl Default for TickScratch {
    fn default() -> Self {
        Self {
            prev_mob_positions: Vec::with_capacity(4096),
            homing_mobs: Vec::new(),
            divinity_mobs: Vec::new(),
            combat: Default::default(),
            skills: Default::default(),
            damage_drains: Vec::new(),
        }
    }
}

/// Borrowed match data visible to readers outside the simulation.
pub struct MatchView<'a> {
    pub bosses: &'a BossRoster,
    pub directors: &'a [DirectorState],
    pub mobs: &'a [MobEntity],
    pub projectiles: &'a [ProjectileEntity],
    pub gems: &'a [SoulGemEntity],
    pub structures: &'a [StructureEntity],
    pub acid_pools: &'a [AcidPoolEntity],
    pub black_holes: &'a [BlackHoleEntity],
    pub spatial_grid: &'a SpatialGrid,
    pub soul_link_tension: f32,
}

pub struct VisualEffects<'a> {
    pub floating_texts: &'a [FloatingTextEntity],
    pub particles: &'a [ParticleEntity],
    pub lightning_arcs: &'a [LightningArc],
    pub move_click_effects: &'a [MoveClickEffect],
    pub screen_shake: f32,
}

pub struct BossModelInfo {
    pub total_synapses: usize,
    pub generation: u32,
    pub fitness: f32,
}

pub struct RenderFrame<'a> {
    pub state: MatchView<'a>,
    pub effects: VisualEffects<'a>,
    pub boss_model: Option<BossModelInfo>,
}

pub struct ReplicationFrame<'a> {
    state: MatchView<'a>,
    pub simulation_tick: u32,
    pub game_time: f32,
    pub match_rules: MatchRules,
    pub is_paused: bool,
    pub pause_initiator: Option<&'a str>,
    pub lightning_arcs: &'a [LightningArc],
    spatial_grid_current: OnceLock<bool>,
}

impl ReplicationFrame<'_> {
    pub(crate) fn state(&self) -> &MatchView<'_> {
        &self.state
    }

    /// Reuse the proof across recipients of this immutable frame.
    pub(crate) fn spatial_grid_current(&self) -> bool {
        *self.spatial_grid_current.get_or_init(|| {
            self.state.spatial_grid.covers_slice(self.state.mobs, |mob| mob.pos)
        })
    }
}

pub struct World {
    pub bosses: BossRoster,
    pub obelisk_contributors: HashMap<usize, HashSet<u8>>,
    pub structure_contributors: HashMap<usize, HashSet<u8>>,
    pub simulation_tick: u32,
    pub game_time: f32, // Игровое время симуляции / сессии
    pub match_rules: MatchRules,
    simulation_rng: Pcg32,

    // Пространственная сетка для O(1) поиска
    pub spatial_grid: SpatialGrid,

    // Сетка сплошной среды для гидродинамики толпы (Continuum Crowds)
    pub crowd_grid: crate::core::crowd::CrowdDensityGrid,
    pub(in crate::ecs) scratch: TickScratch,
    pub(in crate::ecs) presentation: PresentationState,

    // Мобы, снаряды, кристаллы (Data-Oriented плоские массивы)
    pub mobs: Vec<MobEntity>,
    pub projectiles: Vec<ProjectileEntity>,
    pub gems: Vec<SoulGemEntity>,
    pub structures: Vec<StructureEntity>,
    pub acid_pools: Vec<AcidPoolEntity>,
    pub black_holes: Vec<BlackHoleEntity>,

    // Директор
    pub directors: Vec<DirectorState>,

    /// Tick-local packets drained before combat compacts the mob array.
    pub(in crate::ecs) damage_queue: Vec<DamagePacket>,

    pub next_entity_id: usize,
    pub total_damage_dealt_to_boss: f32,
    pub boss_altars_destroyed_total: usize,
    pub boss_obelisks_deactivated_total: usize,
    pub soul_link_tension: f32,
    pub obelisk_cycle_timer: f32,
    pub boss_model: Option<crate::ai::models::BossModel>,
    pub is_headless: bool, // Режим обучения без графики: отключает вложенный параллелизм
    pub is_network_paused: bool, // Глобальная пауза сетевого матча
    pub pause_initiator: Option<String>, // Имя/роль игрока, поставившего матч на паузу
}

impl World {
    pub fn add_coop_boss(&mut self, id: PlayerId, pos: Vec2, name: impl Into<String>, skin: u8) -> bool {
        if id == PRIMARY_BOSS_ID || !valid_boss_id(id) || self.bosses.index_of(id).is_some() {
            return false;
        }
        let old_count = self.boss_player_count();
        if !self.bosses.insert(BossPlayerState::new(id, pos, name, skin)) {
            return false;
        }
        let scale = self.boss_player_count() as f32 / old_count as f32;
        for structure in &mut self.structures {
            if structure.structure_type == crate::content::structures::STRUCTURE_OBELISK {
                structure.health.max *= scale;
                structure.health.current *= scale;
            }
        }
        true
    }

    pub fn boss_by_id(&self, id: PlayerId) -> Option<&BossPlayerState> {
        self.bosses.index_of(id).map(|index| &self.bosses[index])
    }

    pub fn boss_by_id_mut(&mut self, id: PlayerId) -> Option<&mut BossPlayerState> {
        let index = self.bosses.index_of(id)?;
        Some(&mut self.bosses[index])
    }

    pub fn boss_player_count(&self) -> usize {
        self.bosses.len()
    }

    pub fn living_boss_count(&self) -> usize {
        self.bosses.iter().filter(|player| player.boss_health.is_alive()).count()
    }

    pub fn any_boss_alive(&self) -> bool {
        self.bosses.iter().any(|player| player.boss_health.is_alive())
    }

    pub fn nearest_live_boss_pos(&self, from: Vec2) -> Vec2 {
        let mut target = self.bosses[0].boss_pos;
        let mut distance = if self.bosses[0].boss_health.is_alive() {
            from.distance_squared(target)
        } else {
            f32::MAX
        };
        for player in self.bosses.others().iter().filter(|player| player.boss_health.is_alive()) {
            let candidate_distance = from.distance_squared(player.boss_pos);
            if candidate_distance < distance {
                target = player.boss_pos;
                distance = candidate_distance;
            }
        }
        target
    }

    pub fn record_structure_contribution_for(&mut self, boss_id: PlayerId, structure_id: usize) {
        self.structure_contributors
            .entry(structure_id)
            .or_default()
            .insert(boss_id);
    }

    pub fn record_structure_contribution(&mut self, structure_id: usize) {
        self.record_structure_contribution_for(self.bosses[0].id, structure_id);
    }

    pub fn record_obelisk_contribution_for(&mut self, boss_id: PlayerId, structure_id: usize) {
        self.record_structure_contribution_for(boss_id, structure_id);
        self.obelisk_contributors
            .entry(structure_id)
            .or_default()
            .insert(boss_id);
    }

    pub fn record_obelisk_contribution(&mut self, structure_id: usize) {
        self.record_obelisk_contribution_for(self.bosses[0].id, structure_id);
    }

    #[inline]
    pub fn boss_pos_by_id(&self, boss_id: PlayerId) -> Option<Vec2> {
        self.boss_by_id(boss_id).map(|boss| boss.boss_pos)
    }

    #[inline]
    pub fn boss_inventory_by_id(&self, boss_id: PlayerId) -> Option<&BossInventory> {
        self.boss_by_id(boss_id).map(|boss| &boss.boss_inventory)
    }

    #[inline]
    pub fn heal_boss_by_id(&mut self, boss_id: PlayerId, amount: f32) {
        if amount > 0.0 && let Some(boss) = self.boss_by_id_mut(boss_id) {
            boss.boss_health.heal(amount);
        }
    }

    pub fn grant_boss_player_xp(&mut self, player_id: PlayerId, amount: f32) {
        if let Some(boss) = self.boss_by_id_mut(player_id) && boss.boss_health.is_alive() {
            boss.pending_level_ups += boss.boss_inventory.add_xp(amount);
        }
    }

    /// Distributes XP among living Bosses. Downed actors keep their slots and XP.
    pub fn grant_shared_boss_xp(&mut self, total_xp: f32) {
        if total_xp <= 0.0 {
            return;
        }
        let living_count = self.living_boss_count();
        if living_count == 0 {
            return;
        }
        let share = total_xp / living_count as f32;
        for player in self.bosses.iter_mut().filter(|player| player.boss_health.is_alive()) {
            player.pending_level_ups += player.boss_inventory.add_xp(share);
        }
    }

    pub fn presentation_enabled(&self) -> bool {
        !self.is_headless && !self.presentation.suppressed
    }

    pub(crate) fn match_view(&self) -> MatchView<'_> {
        MatchView {
            bosses: &self.bosses,
            directors: &self.directors,
            mobs: &self.mobs,
            projectiles: &self.projectiles,
            gems: &self.gems,
            structures: &self.structures,
            acid_pools: &self.acid_pools,
            black_holes: &self.black_holes,
            spatial_grid: &self.spatial_grid,
            soul_link_tension: self.soul_link_tension,
        }
    }

    pub fn visual_effects(&self) -> VisualEffects<'_> {
        self.presentation.visual_effects()
    }

    pub fn render_frame(&self) -> RenderFrame<'_> {
        RenderFrame {
            state: self.match_view(),
            effects: self.visual_effects(),
            boss_model: self.boss_model.as_ref().map(|model| BossModelInfo {
                total_synapses: model.total_synapses,
                generation: model.generation,
                fitness: model.fitness,
            }),
        }
    }

    pub fn replication_frame(&self) -> ReplicationFrame<'_> {
        ReplicationFrame {
            state: self.match_view(),
            simulation_tick: self.simulation_tick,
            game_time: self.game_time,
            match_rules: self.match_rules,
            is_paused: self.is_network_paused,
            pause_initiator: self.pause_initiator.as_deref(),
            lightning_arcs: &self.presentation.lightning_arcs,
            spatial_grid_current: OnceLock::new(),
        }
    }

    pub(crate) fn set_presentation_suppressed(&mut self, suppressed: bool) {
        self.presentation.suppressed = suppressed;
    }

    pub(crate) fn clear_transient_visuals(&mut self) {
        self.presentation.particles.clear();
        self.presentation.floating_texts.clear();
    }

    pub(in crate::ecs) fn emit_particle(&mut self, event: ParticleEntity) {
        if self.presentation_enabled() {
            self.presentation.emit_particle(event);
        }
    }

    pub(in crate::ecs) fn emit_lightning_arc(&mut self, start: Vec2, end: Vec2, lifetime: f32) {
        if self.presentation_enabled() {
            self.presentation.lightning_arcs.push((start, end, lifetime));
        }
    }

    pub(crate) fn replace_replicated_arcs(&mut self, arcs: impl IntoIterator<Item = LightningArc>) {
        self.presentation.replace_replicated_arcs(arcs);
    }

    pub(in crate::ecs) fn age_local_effects(&mut self, dt: f32) {
        let effects = &mut self.presentation;
        effects.floating_texts.retain_mut(|text| {
            text.pos += text.vel * dt;
            text.lifetime -= dt;
            text.lifetime > 0.0
        });
        effects.particles.retain_mut(|particle| {
            particle.pos += particle.vel * dt;
            particle.vel *= 0.95;
            particle.lifetime -= dt;
            particle.lifetime > 0.0
        });
        if effects.screen_shake > 0.0 {
            effects.screen_shake = (effects.screen_shake - dt * 15.0).max(0.0);
        }
        effects.move_click_effects.retain_mut(|effect| {
            effect.timer -= dt;
            effect.timer > 0.0
        });
    }

    pub fn shake_screen(&mut self, amount: f32) {
        if self.presentation_enabled() {
            self.presentation.screen_shake = amount;
        }
    }

    pub fn push_audio(&mut self, event: AudioEvent) {
        if self.presentation_enabled() && self.presentation.audio_events.len() < 32 {
            self.presentation.audio_events.push(event);
        }
    }

    pub(crate) fn pending_audio_events(&self) -> &[AudioEvent] {
        &self.presentation.audio_events
    }

    pub(crate) fn drain_audio_events(&mut self) -> impl Iterator<Item = AudioEvent> + '_ {
        self.presentation.audio_events.drain(..)
    }

    pub(crate) fn pending_damage_count(&self) -> usize {
        self.damage_queue.len()
    }

    pub fn new() -> Self {
        Self::with_rng(game_rng_state(), false)
    }

    pub fn interactive() -> Self {
        let seed = getrandom::u64().unwrap_or_else(|_| fastrand::u64(..));
        Self::seeded(seed, false)
    }

    pub fn seeded(seed: u64, is_headless: bool) -> Self {
        Self::with_rng(Pcg32::new(seed), is_headless)
    }

    /// Authority entry point for a tick or a command. Use the existing stream within the phase.
    pub(crate) fn run_authoritative<T>(&mut self, run: impl FnOnce(&mut Self) -> T) -> T {
        let (result, updated) = with_game_rng(self.simulation_rng, || run(self));
        self.simulation_rng = updated;
        result
    }

    pub(crate) fn simulation_rng_preview(&self) -> u32 {
        let mut rng = self.simulation_rng;
        rng.next_u32()
    }

    fn with_rng(simulation_rng: Pcg32, is_headless: bool) -> Self {
        Self {
            bosses: BossRoster(vec![BossPlayerState::new(
                PRIMARY_BOSS_ID,
                Vec2::new(crate::core::MAP_WIDTH * 0.5, crate::core::MAP_HEIGHT * 0.5),
                "Игрок",
                0,
            )]),
            obelisk_contributors: HashMap::new(),
            structure_contributors: HashMap::new(),
            simulation_tick: 0,
            game_time: 0.0,
            match_rules: MatchRules::default(),
            simulation_rng,
            spatial_grid: SpatialGrid::new(crate::core::MAP_WIDTH, crate::core::MAP_HEIGHT),
            crowd_grid: crate::core::crowd::CrowdDensityGrid::new(crate::core::MAP_WIDTH, crate::core::MAP_HEIGHT),
            scratch: TickScratch::default(),
            presentation: if is_headless { PresentationState::default() } else { PresentationState::interactive() },
            mobs: Vec::with_capacity(3000),
            projectiles: Vec::with_capacity(1500),
            gems: Vec::with_capacity(3000),
            structures: Vec::new(),
            acid_pools: Vec::new(),
            black_holes: Vec::new(),
            directors: vec![DirectorState::new(1)],
            damage_queue: Vec::new(),
            next_entity_id: 1,
            total_damage_dealt_to_boss: 0.0,
            boss_altars_destroyed_total: 0,
            boss_obelisks_deactivated_total: 0,
            soul_link_tension: 0.0,
            obelisk_cycle_timer: 60.0,
            // Модель загружается один раз в main.rs / симуляции, а не на каждом World::new().
            boss_model: None,
            is_headless,
            is_network_paused: false,
            pause_initiator: None,
        }
    }

    pub fn queue_boss_waypoint(&mut self, requested: Vec2, append: bool) {
        if let Some(effect) = self.bosses[0].queue_waypoint(requested, append)
            && self.presentation_enabled()
        {
            self.presentation.move_click_effects.push(effect);
        }
    }

    pub fn alloc_id(&mut self) -> usize {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        id
    }

    /// Перестраивает пространственную сетку по текущему списку мобов.
    /// Индексы соответствуют ячейкам в момент сборки. Перемещение между
    /// ячейками и изменение порядка элементов могут его нарушить.
    pub fn rebuild_spatial_grid(&mut self) {
        self.spatial_grid.rebuild_from_slice(&self.mobs, |mob| mob.pos);
    }

    pub fn add_floating_text(&mut self, pos: Vec2, text: String, color: Color, scale: f32) {
        if self.presentation_enabled() {
            self.presentation.add_floating_text(pos, text, color, scale);
        }
    }

    pub fn spawn_particles(&mut self, pos: Vec2, count: usize, color: Color, speed_range: f32) {
        if !self.presentation_enabled() {
            return;
        }
        if self.presentation.particles.len() + count < 1500 {
            for _ in 0..count {
                let angle = crate::core::visual_rand::gen_range(0.0, std::f32::consts::PI * 2.0);
                let speed = crate::core::visual_rand::gen_range(20.0, speed_range);
                let vel = Vec2::new(angle.cos(), angle.sin()) * speed;
                let lifetime = crate::core::visual_rand::gen_range(0.2, 0.5);
                self.presentation.particles.push(ParticleEntity {
                    pos,
                    vel,
                    color,
                    radius: crate::core::visual_rand::gen_range(1.5, 3.5),
                    lifetime,
                    max_lifetime: lifetime,
                });
            }
        }
    }
}
