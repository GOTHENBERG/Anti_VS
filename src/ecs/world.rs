use glam::Vec2;
use super::mobs::{MobTable, VisibleMobs};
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
    pub id: usize,
    pub pos: Vec2,
    pub radius: f32,
    pub lifetime: f32,
    pub dps: f32,
    pub corrosive: bool, // Снимает ли броню
    pub is_director_source: bool, // Принадлежит ли Директору (дамажит босса, а не мобов игрока!)
    pub owner_boss_id: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct MoveClickEffect {
    pub pos: Vec2,
    pub timer: f32,
    pub duration: f32,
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
        super::directors::DirectorMut::from(self).spend_points(cost)
    }

    pub fn altar_cooldown_for_tier(&self, tier: u8) -> f32 {
        super::directors::DirectorRef::from(self).altar_cooldown_for_tier(tier)
    }

    pub fn set_altar_cooldown_for_tier(&mut self, tier: u8, seconds: f32) {
        super::directors::DirectorMut::from(self).set_altar_cooldown_for_tier(tier, seconds)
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
    pub fn queue_waypoint(&mut self, requested: Vec2, append: bool) -> Option<MoveClickEffect> {
        super::bosses::BossMut::from(self).queue_waypoint(requested, append)
    }

    /// Reports applied HP loss to combat telemetry and the caller's match total.
    pub fn apply_damage(&mut self, amount: f32, damage_type: DamageType, source: DamageSourceKind) -> f32 {
        super::bosses::BossMut::from(self).apply_damage(amount, damage_type, source)
    }

    pub fn apply_poison_hazard(&mut self, dps: f32, dt: f32) -> f32 {
        super::bosses::BossMut::from(self).apply_poison_hazard(dps, dt)
    }

    pub fn new(id: PlayerId, pos: Vec2, name: impl Into<String>, skin: u8) -> Self {
        Self::with_inventory(id, pos, name.into(), skin, BossInventory::new())
    }

    pub fn with_inventory(id: PlayerId, pos: Vec2, name: String, skin: u8, inventory: BossInventory) -> Self {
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
pub use super::bosses::BossTable as BossRoster;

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
    pub directors: &'a super::directors::DirectorTable,
    pub mobs: &'a VisibleMobs,
    pub mob_speeds: &'a [f32],
    pub mob_resistances: &'a [Resistances],
    pub projectiles: &'a super::projectiles::ProjectileTable,
    pub gems: &'a super::gems::GemTable,
    pub structures: &'a super::structures::StructureTable,
    pub acid_pools: &'a super::acid_pools::AcidPoolTable,
    pub black_holes: &'a super::black_holes::BlackHoleTable,
    pub spatial_grid: &'a SpatialGrid,
    pub soul_link_tension: f32,
}

pub type LightningArc = (Vec2, Vec2, f32);
pub const LIGHTNING_ARC_LIFETIME: f32 = 0.22;
pub const DEATH_RAY_LIFETIME: f32 = 0.28;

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
    pub fn state(&self) -> &MatchView<'_> {
        &self.state
    }

    /// Reuse the proof across recipients of this immutable frame.
    pub fn spatial_grid_current(&self) -> bool {
        *self.spatial_grid_current.get_or_init(|| {
            self.state.spatial_grid.covers_slice(self.state.mobs.positions(), |&pos| pos)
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
    pub(in crate::ecs) lightning_arcs: Vec<LightningArc>,

    // Мобы, снаряды, кристаллы (Data-Oriented плоские массивы)
    pub mobs: MobTable,
    pub projectiles: super::projectiles::ProjectileTable,
    pub gems: super::gems::GemTable,
    used_gem_ids: HashSet<usize>,
    next_reward_gem_id: usize,
    pub structures: super::structures::StructureTable,
    pub acid_pools: super::acid_pools::AcidPoolTable,
    pub black_holes: super::black_holes::BlackHoleTable,

    // Директор
    pub directors: super::directors::DirectorTable,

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
        for structure in self.structures.iter_mut() {
            if *structure.structure_type == crate::content::structures::STRUCTURE_OBELISK {
                structure.health.max *= scale;
                structure.health.current *= scale;
            }
        }
        true
    }

    pub fn boss_by_id(&self, id: PlayerId) -> Option<super::bosses::BossRef<'_>> {
        self.bosses.index_of(id).map(|index| self.bosses.row(index))
    }

    pub fn boss_by_id_mut(&mut self, id: PlayerId) -> Option<super::bosses::BossMut<'_>> {
        let index = self.bosses.index_of(id)?;
        Some(self.bosses.row_mut(index))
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
        let mut target = self.bosses.boss_pos[0];
        let mut distance = if self.bosses.boss_health[0].is_alive() {
            from.distance_squared(target)
        } else {
            f32::MAX
        };
        for player in self.bosses.others().filter(|player| player.boss_health.is_alive()) {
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
        self.record_structure_contribution_for(self.bosses.id[0], structure_id);
    }

    pub fn record_obelisk_contribution_for(&mut self, boss_id: PlayerId, structure_id: usize) {
        self.record_structure_contribution_for(boss_id, structure_id);
        self.obelisk_contributors
            .entry(structure_id)
            .or_default()
            .insert(boss_id);
    }

    pub fn record_obelisk_contribution(&mut self, structure_id: usize) {
        self.record_obelisk_contribution_for(self.bosses.id[0], structure_id);
    }

    #[inline]
    pub fn boss_pos_by_id(&self, boss_id: PlayerId) -> Option<Vec2> {
        self.boss_by_id(boss_id).map(|boss| boss.boss_pos)
    }

    #[inline]
    pub fn boss_inventory_by_id(&self, boss_id: PlayerId) -> Option<&BossInventory> {
        self.boss_by_id(boss_id).map(|boss| boss.boss_inventory)
    }

    #[inline]
    pub fn heal_boss_by_id(&mut self, boss_id: PlayerId, amount: f32) {
        if amount > 0.0 && let Some(boss) = self.boss_by_id_mut(boss_id) {
            boss.boss_health.heal(amount);
        }
    }

    pub fn grant_boss_player_xp(&mut self, player_id: PlayerId, amount: f32) {
        if let Some(boss) = self.boss_by_id_mut(player_id) && boss.boss_health.is_alive() {
            *boss.pending_level_ups += boss.boss_inventory.add_xp(amount);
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
            *player.pending_level_ups += player.boss_inventory.add_xp(share);
        }
    }

    pub fn match_view(&self) -> MatchView<'_> {
        MatchView {
            bosses: &self.bosses,
            directors: &self.directors,
            mobs: self.mobs.visible(),
            mob_speeds: self.mobs.speeds(),
            mob_resistances: self.mobs.resistances(),
            projectiles: &self.projectiles,
            gems: &self.gems,
            structures: &self.structures,
            acid_pools: &self.acid_pools,
            black_holes: &self.black_holes,
            spatial_grid: &self.spatial_grid,
            soul_link_tension: self.soul_link_tension,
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
            lightning_arcs: &self.lightning_arcs,
            spatial_grid_current: OnceLock::new(),
        }
    }

    pub fn lightning_arcs(&self) -> &[LightningArc] {
        &self.lightning_arcs
    }

    pub(in crate::ecs) fn emit_lightning_arc(&mut self, start: Vec2, end: Vec2, lifetime: f32) {
        self.lightning_arcs.push((start, end, lifetime));
    }

    pub fn replace_replicated_arcs(&mut self, arcs: impl IntoIterator<Item = LightningArc>) {
        self.lightning_arcs.clear();
        self.lightning_arcs.extend(arcs);
    }

    pub fn pending_damage_count(&self) -> usize {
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
    pub fn run_authoritative<T>(&mut self, run: impl FnOnce(&mut Self) -> T) -> T {
        let (result, updated) = with_game_rng(self.simulation_rng, || run(self));
        self.simulation_rng = updated;
        result
    }

    #[cfg(feature = "state-observer")]
    pub(crate) fn observer_stored_rng(&self) -> Pcg32 {
        // Deliberately exhaustive shape guard. The visitor ledger classifies storage, logical
        // derived witnesses and replicated presentation independently from physical scratch.
        let Self {
            bosses: _, obelisk_contributors: _, structure_contributors: _,
            simulation_tick: _, game_time: _, match_rules: _, simulation_rng: _,
            spatial_grid: _, crowd_grid: _, scratch: _, lightning_arcs: _,
            mobs: _, projectiles: _, gems: _, used_gem_ids: _, next_reward_gem_id: _,
            structures: _, acid_pools: _, black_holes: _, directors: _, damage_queue: _,
            next_entity_id: _, total_damage_dealt_to_boss: _, boss_altars_destroyed_total: _,
            boss_obelisks_deactivated_total: _, soul_link_tension: _, obelisk_cycle_timer: _,
            boss_model: _, is_headless: _, is_network_paused: _, pause_initiator: _,
        } = self;
        self.simulation_rng
    }

    #[cfg(feature = "state-observer")]
    pub(crate) fn observer_gem_allocator(&self) -> (usize, &HashSet<usize>) {
        (self.next_reward_gem_id, &self.used_gem_ids)
    }

    pub fn simulation_rng_preview(&self) -> u32 {
        let mut rng = self.simulation_rng;
        rng.next_u32()
    }

    fn with_rng(simulation_rng: Pcg32, is_headless: bool) -> Self {
        Self {
            bosses: BossRoster::from_players(vec![BossPlayerState::new(
                PRIMARY_BOSS_ID,
                Vec2::new(crate::core::MAP_WIDTH * 0.5, crate::core::MAP_HEIGHT * 0.5),
                "Игрок",
                0,
            )]).expect("primary Boss is valid"),
            obelisk_contributors: HashMap::new(),
            structure_contributors: HashMap::new(),
            simulation_tick: 0,
            game_time: 0.0,
            match_rules: MatchRules::default(),
            simulation_rng,
            spatial_grid: SpatialGrid::new(crate::core::MAP_WIDTH, crate::core::MAP_HEIGHT),
            crowd_grid: crate::core::crowd::CrowdDensityGrid::new(crate::core::MAP_WIDTH, crate::core::MAP_HEIGHT),
            scratch: TickScratch::default(),
            lightning_arcs: Vec::new(),
            mobs: MobTable::with_capacity(3000),
            projectiles: super::projectiles::ProjectileTable::with_capacity(1500),
            gems: super::gems::GemTable::with_capacity(3000),
            used_gem_ids: HashSet::new(),
            next_reward_gem_id: usize::MAX,
            structures: super::structures::StructureTable::new(),
            acid_pools: super::acid_pools::AcidPoolTable::new(),
            black_holes: super::black_holes::BlackHoleTable::new(),
            directors: [DirectorState::new(1)].into_iter().collect(),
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

    pub fn queue_boss_waypoint(&mut self, requested: Vec2, append: bool) -> Option<MoveClickEffect> {
        self.bosses.row_mut(0).queue_waypoint(requested, append)
    }

    pub fn insert_dropped_gem(&mut self, mut gem: SoulGemEntity) {
        self.assign_drop_ids(std::slice::from_mut(&mut gem), None);
        self.gems.push(gem);
    }

    pub(super) fn append_dropped_gems(
        &mut self,
        drops: &mut Vec<SoulGemEntity>,
        external_ids: &mut Vec<usize>,
    ) {
        if drops.is_empty() {
            return;
        }
        self.assign_drop_ids(drops, Some(external_ids));
        external_ids.clear();
        self.gems.append(drops);
    }

    /// Claim IDs in drop order before extending the columns. Earlier drops in this
    /// batch are already in the ledger, so only the original rows need checking.
    fn assign_drop_ids(&mut self, drops: &mut [SoulGemEntity], external_ids: Option<&mut Vec<usize>>) {
        let live = &self.gems.id[..];
        let issued = &mut self.used_gem_ids;
        issued.reserve(drops.len());

        // A direct GemTable::push (e.g. a fixture) can bypass the ledger. Index
        // only those exceptions for large waves; normal play allocates no index.
        let external = external_ids
            .filter(|_| drops.len() >= 128 && live.len() >= 64)
            .map(|index| {
                index.clear();
                index.extend(live.iter().copied().filter(|id| !issued.contains(id)));
                index.sort_unstable();
                index.as_slice()
            });
        let mut claim = |id| {
            let occupied = external.map_or_else(|| live.contains(&id), |index| index.binary_search(&id).is_ok());
            !occupied && issued.insert(id)
        };
        for gem in drops {
            if !claim(gem.id) {
                while !claim(self.next_reward_gem_id) {
                    self.next_reward_gem_id -= 1;
                }
                gem.id = self.next_reward_gem_id;
                self.next_reward_gem_id -= 1;
            }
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
        self.spatial_grid.rebuild_from_positions(self.mobs.visible().positions());
    }
}
