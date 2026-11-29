use serde::{Deserialize, Serialize};
use crate::ecs::components::inventory::{PassiveType, WeaponType};

/// Версия сериализуемого формата модели.
pub const MODEL_FORMAT_VERSION: u32 = 11;
/// Версия правил, по которым рассчитан fitness.
pub const FITNESS_RULES_VERSION: u32 = 12;

pub(super) fn invalidate_stale_fitness(fitness: &mut f32, version: u32) {
    if version != FITNESS_RULES_VERSION || !fitness.is_finite() {
        *fitness = f32::NEG_INFINITY;
    }
}

fn deserialize_fitness<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    // JSON represents the unscored sentinel as null, including for a retained incumbent.
    if deserializer.is_human_readable() {
        Option::<f32>::deserialize(deserializer).map(|score| score.unwrap_or(f32::NEG_INFINITY))
    } else {
        f32::deserialize(deserializer)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BossModel {
    pub version: String,
    #[serde(default)]
    pub model_version: u32,
    #[serde(default)]
    pub fitness_version: u32,
    pub generation: u32,
    #[serde(deserialize_with = "deserialize_fitness")]
    pub fitness: f32,
    pub avg_survival_time: f32,
    pub total_synapses: usize,

    // Полносвязная глубокая нейросеть (260 сенсоров -> 64 -> 48 -> 7 выходов)
    #[serde(default)]
    pub neural_net: Option<crate::ai::neural_net::NeuralNet>,

    // Поведенческие веса потенциальных полей
    pub mob_repulsion_weight: f32,      // Сила отталкивания от мобов (300.0 - 600.0)
    pub gem_attraction_weight: f32,     // Сила притяжения к кристаллам душ (120.0 - 380.0)
    pub altar_siege_aggression: f32,    // Агрессия штурма вражеских Алтарей Крови (150.0 - 400.0)
    pub sniper_hunt_aggression: f32,    // Агрессия фланкирования культистов-стрелков (180.0 - 450.0)
    pub wall_repel_weight: f32,         // Отталкивание от стен арены (400.0 - 750.0)

    // Боевые триггеры
    pub dash_danger_threshold: usize,   // Число мобов в радиусе 90px для рывка (8 - 18)
    pub retreat_hp_threshold: f32,      // Порог здоровья для панического отступления (0.20 - 0.45)
    pub sniper_engage_min_count: usize, // Сколько стрелков триггерят анти-снайперский натиск (1 - 4)

    // Приоритеты выбора оружия при Level-Up (20 базовых семейств)
    #[serde(default = "default_weapon_priorities")]
    pub weapon_priorities: Vec<f32>,

    // Приоритеты выбора пассивок при Level-Up (29 пассивок и реликвий)
    #[serde(default = "default_passive_priorities")]
    pub passive_priorities: Vec<f32>,

    // Генетические веса 6 имба-архетипов билдостроения:
    // [0] Инфернальный Пиромант (Огонь, Пламя, Сердце Пироманта)
    // [1] Сверхпроводящий Громовержец (Молния, Тесла, Лира, Монета Удачи)
    // [2] Несокрушимый Бастион (Орбиты, Молот, Щиты, Филактерия)
    // [3] Аннигилятор Бездны (Луч Смерти, Сингулярность, Око Колосса)
    // [4] Кровавый Жнец (Топор, Кинжалы, Вампиризм, Монета Удачи)
    // [5] Звёздный Охотник (Лук, Ракеты, Самонаведение, Орлиный Глаз)
    #[serde(default = "default_combo_archetype_weights")]
    pub combo_archetype_weights: Vec<f32>,

    // Степень стремления к сбору синергий (1.0 = норма, 2.5 = фанатичный поиск комбо)
    #[serde(default = "default_synergy_seeking_weight")]
    pub synergy_seeking_weight: f32,
}

pub fn default_combo_archetype_weights() -> Vec<f32> {
    vec![1.5, 1.5, 1.5, 1.5, 1.5, 1.5]
}

/// Семантические семейства для выбора сборки Босса и наблюдений Директора.
/// Общая таблица не даёт сенсорам и политике выбора перков разойтись.
pub fn weapon_archetypes(kind: WeaponType) -> &'static [usize] {
    match kind {
        WeaponType::FireAura | WeaponType::NetherBlaze | WeaponType::FallingLuminary | WeaponType::ArmageddonStorm => &[0],
        WeaponType::BrimstoneRay | WeaponType::InfernalCataclysm => &[0, 3],
        WeaponType::ThunderOrb | WeaponType::ThunderstormWrath | WeaponType::ChainLightning | WeaponType::StormGodWrath | WeaponType::ChainFrost | WeaponType::AbsoluteZero => &[1],
        WeaponType::HolyHammer | WeaponType::LightBastion | WeaponType::AegisOrbiters | WeaponType::InvincibleBastion | WeaponType::WindBlade | WeaponType::BladeSquall => &[2],
        WeaponType::ArcaneScepter | WeaponType::DeathRay | WeaponType::SingularityOrb | WeaponType::EventHorizon | WeaponType::VoidRift | WeaponType::SingularityCollapse => &[3],
        WeaponType::ExecutionerAxe | WeaponType::WhirlwindCleaver | WeaponType::BloodDaggers | WeaponType::BloodHarvest | WeaponType::PoisonOrbs | WeaponType::ToxicPestilence => &[4],
        WeaponType::CelestialBow | WeaponType::StarfallBarrage | WeaponType::MissileSwarm | WeaponType::DoomsdayBarrage | WeaponType::DivineBell | WeaponType::CathedralAura | WeaponType::SoulPhantoms | WeaponType::BansheeWail => &[5],
        WeaponType::IceShards | WeaponType::BlizzardStorm => &[1, 2],
        WeaponType::SacredScriptures | WeaponType::InfernalLiturgy => &[0, 2],
        WeaponType::FaithBoomerang | WeaponType::HeavenlyJudgment => &[2, 5],
        WeaponType::CursedChalice | WeaponType::BloodDeluge => &[0, 4],
        WeaponType::VampiricAura | WeaponType::SoulFeast => &[4],
        WeaponType::RunicPrism | WeaponType::SpatialShatter => &[3, 5],
        WeaponType::AbyssalBeam | WeaponType::ApocalypseCascade => &[3],
        WeaponType::ChronoStasis | WeaponType::InfiniteDilation => &[1],
        WeaponType::AstralCloak | WeaponType::BloodEmperorShroud => &[2],
    }
}

pub fn passive_archetypes(kind: PassiveType) -> &'static [usize] {
    match kind {
        PassiveType::Pyromaniac | PassiveType::CrimsonHeartstone | PassiveType::SolarRelic => &[0],
        PassiveType::TeslaCoil | PassiveType::StaticCore | PassiveType::UkuleleResonance | PassiveType::ChronoHourglass => &[1],
        PassiveType::LightArmor | PassiveType::TitanAegis | PassiveType::RevivalPhylactery | PassiveType::CalamityMortar | PassiveType::TitanBloodArmor => &[2],
        PassiveType::ColossalEye | PassiveType::CooldownTome | PassiveType::PrismaticFocus | PassiveType::ElderMageShard | PassiveType::AbyssalBrazier => &[3],
        PassiveType::OccultPrism | PassiveType::SoulHarvester | PassiveType::CorrosiveFlask | PassiveType::AbyssalCurseStone => &[4],
        PassiveType::EagleScope | PassiveType::BlessedHeart | PassiveType::DivinityAura | PassiveType::SpeedGloves | PassiveType::TwinPrism | PassiveType::GoldenSeal => &[5],
        PassiveType::GiantHeart | PassiveType::SporeMushroom | PassiveType::MoonDew => &[0, 2],
        PassiveType::FortuneCoin | PassiveType::FateWeaver => &[1, 4],
        PassiveType::DoomedBlade => &[4, 5],
        PassiveType::FrostRing => &[1, 2],
        PassiveType::MagnetSphere => &[3, 4],
        PassiveType::FrenzyIchor => &[0, 2],
        PassiveType::MartyrVanguard => &[2, 5],
    }
}

pub fn default_synergy_seeking_weight() -> f32 {
    1.6
}

pub fn default_weapon_priorities() -> Vec<f32> {
    vec![
        1.2, 1.4, 1.5, 1.3, 1.3, 1.1, 1.4, 1.3, 1.5, 1.4, // 1..10
        1.5, 1.4, 1.6, 1.5, 1.5, 1.6, 1.4, 1.7, 1.6, 1.8, // 11..20
        1.7, 1.6, 1.5, 1.6, 1.8, 1.9, 1.7, 1.8,             // 21..28 (Новый мета-арсенал)
    ]
}

pub fn default_passive_priorities() -> Vec<f32> {
    vec![
        1.3, 1.5, 1.4, 1.4, 1.2, 1.2, 1.5, 1.3, 1.3, 1.4, 1.5, 1.6, 1.4, 1.5, // 1..14 (Базовые пассивки)
        1.8, 1.7, 1.6, 1.8, 2.0, 1.6, 1.5, 1.7, 1.6, 1.6, 1.7, 1.5, 1.6, 1.7, // 15..28 (Легендарные реликвии)
        1.6,                                                                   // 29: Споровый Мицелий
        1.9, 1.7, 1.8, 1.8, 1.9, 1.7,                                         // 30..35 (Призма Удвоения, Жаровня Бездны, Проклятие, Лунная Роса, Печать, Кровавый Титан)
    ]
}

pub fn default_squad_weights() -> Vec<f32> {
    vec![
        1.0, 1.5, 2.5, 1.8, 2.2, 2.0, 2.4, 2.8, // Тиры 1..8 (Орда)
        1.4, 1.8, 2.6, 2.2, 2.5, 2.2, 2.7, 3.2, // Тиры 9..16 (Легион)
    ]
}

impl BossModel {
    pub(crate) const DEFAULT_MOB_REPULSION: f32 = 440.0;
    pub(crate) const DEFAULT_GEM_ATTRACTION: f32 = 220.0;
    pub(crate) const DEFAULT_DASH_DANGER: usize = 13;
    pub(crate) const DEFAULT_RETREAT_HP: f32 = 0.32;
}

impl Default for BossModel {
    fn default() -> Self {
        let net = crate::ai::neural_net::NeuralNet::new();
        let synapses = net.total_synapses();
        Self {
            version: "v4.0-coevolution".to_string(),
            model_version: MODEL_FORMAT_VERSION,
            fitness_version: FITNESS_RULES_VERSION,
            generation: 0,
            fitness: f32::NEG_INFINITY,
            avg_survival_time: 0.0,
            total_synapses: synapses,
            neural_net: Some(net),
            mob_repulsion_weight: Self::DEFAULT_MOB_REPULSION,
            gem_attraction_weight: Self::DEFAULT_GEM_ATTRACTION,
            altar_siege_aggression: 280.0,
            sniper_hunt_aggression: 320.0,
            wall_repel_weight: 560.0,
            dash_danger_threshold: Self::DEFAULT_DASH_DANGER,
            retreat_hp_threshold: Self::DEFAULT_RETREAT_HP,
            sniper_engage_min_count: 2,
            weapon_priorities: default_weapon_priorities(),
            passive_priorities: default_passive_priorities(),
            combo_archetype_weights: default_combo_archetype_weights(),
            synergy_seeking_weight: default_synergy_seeking_weight(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DirectorModel {
    pub version: String,
    #[serde(default)]
    pub model_version: u32,
    #[serde(default)]
    pub fitness_version: u32,
    pub generation: u32,
    #[serde(deserialize_with = "deserialize_fitness")]
    pub fitness: f32,
    pub avg_boss_kill_time: f32,

    // Глубокая многоголовая нейросеть Директора (177 -> 64 -> 48, 3 головы)
    #[serde(default)]
    pub neural_net: Option<crate::ai::neural_net::DirectorBrainNet>,
    #[serde(default)]
    pub total_synapses: usize,

    // Веса предпочтения призыва отрядов (сохранены для обратной совместимости)
    #[serde(default = "default_squad_weights")]
    pub squad_spawn_weights: Vec<f32>,

    // Вес постройки Алтарей Крови (для обратной совместимости)
    pub altar_build_priority: f32,
    pub soul_reserve_threshold: f32,
}

impl Default for DirectorModel {
    fn default() -> Self {
        let net = crate::ai::neural_net::DirectorBrainNet::new();
        let synapses = net.total_synapses();
        Self {
            version: "v4.0-coevolution".to_string(),
            model_version: MODEL_FORMAT_VERSION,
            fitness_version: FITNESS_RULES_VERSION,
            generation: 0,
            fitness: f32::NEG_INFINITY,
            avg_boss_kill_time: 0.0,
            neural_net: Some(net),
            total_synapses: synapses,
            squad_spawn_weights: default_squad_weights(),
            altar_build_priority: 0.85,
            soul_reserve_threshold: 40.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrainingStats {
    pub total_generations: usize,
    pub total_matches_played: usize,
    pub best_boss_survival_time: f32,
    pub best_boss_level: u32,
    pub best_director_kill_time: f32,
    pub timestamp: String,
    #[serde(default)]
    pub fitness_formula: String,
}
