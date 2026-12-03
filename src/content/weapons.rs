use serde::{Deserialize, Serialize};
use crate::ecs::components::combat::DamageType;
use crate::ecs::components::inventory::{MAX_WEAPON_LEVEL, PassiveType, WeaponSlot, WeaponType};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvolutionRecipe {
    pub base: WeaponType,
    pub passive: PassiveType,
    pub evolved: WeaponType,
}

impl EvolutionRecipe {
    pub const WEAPON_LEVEL: u8 = MAX_WEAPON_LEVEL;
    pub const PASSIVE_LEVEL: u8 = 1;
    pub const DAMAGE_MULTIPLIER: f32 = 1.8;
    pub const COOLDOWN_MULTIPLIER: f32 = 0.7;
}

impl WeaponDefinition {
    pub fn initial_slot(&self) -> WeaponSlot {
        WeaponSlot {
            kind: self.kind, level: 1, cooldown_timer: 0.0,
            base_cooldown: self.base_cooldown, damage: self.base_damage,
            is_evolved: self.is_evolution, limit_break_level: 0, bonus_projectiles: 0,
        }
    }
}

pub fn upgrade_weapon_stats(damage: f32, cooldown: f32) -> (f32, f32) {
    (damage + 8.0, (cooldown * 0.94).max(0.3))
}

pub fn evolution_for_passive(kind: PassiveType) -> impl Iterator<Item = &'static EvolutionRecipe> {
    EVOLUTION_RECIPES.iter().filter(move |recipe| recipe.passive == kind)
}

pub const EVOLUTION_RECIPES: [EvolutionRecipe; 28] = {
    use WeaponType::*;
    [
        EvolutionRecipe { base: WindBlade, passive: PassiveType::SpeedGloves, evolved: BladeSquall },
        EvolutionRecipe { base: FireAura, passive: PassiveType::GiantHeart, evolved: NetherBlaze },
        EvolutionRecipe { base: ArcaneScepter, passive: PassiveType::CooldownTome, evolved: DeathRay },
        EvolutionRecipe { base: HolyHammer, passive: PassiveType::LightArmor, evolved: LightBastion },
        EvolutionRecipe { base: IceShards, passive: PassiveType::FrostRing, evolved: BlizzardStorm },
        EvolutionRecipe { base: PoisonOrbs, passive: PassiveType::CorrosiveFlask, evolved: ToxicPestilence },
        EvolutionRecipe { base: ExecutionerAxe, passive: PassiveType::CrimsonHeartstone, evolved: WhirlwindCleaver },
        EvolutionRecipe { base: CelestialBow, passive: PassiveType::EagleScope, evolved: StarfallBarrage },
        EvolutionRecipe { base: ThunderOrb, passive: PassiveType::ChronoHourglass, evolved: ThunderstormWrath },
        EvolutionRecipe { base: BloodDaggers, passive: PassiveType::MagnetSphere, evolved: BloodHarvest },
        EvolutionRecipe { base: SingularityOrb, passive: PassiveType::TeslaCoil, evolved: EventHorizon },
        EvolutionRecipe { base: ChainFrost, passive: PassiveType::FortuneCoin, evolved: AbsoluteZero },
        EvolutionRecipe { base: BrimstoneRay, passive: PassiveType::PrismaticFocus, evolved: InfernalCataclysm },
        EvolutionRecipe { base: MissileSwarm, passive: PassiveType::TitanAegis, evolved: DoomsdayBarrage },
        EvolutionRecipe { base: ChainLightning, passive: PassiveType::StaticCore, evolved: StormGodWrath },
        EvolutionRecipe { base: DivineBell, passive: PassiveType::DivinityAura, evolved: CathedralAura },
        EvolutionRecipe { base: SoulPhantoms, passive: PassiveType::SoulHarvester, evolved: BansheeWail },
        EvolutionRecipe { base: AegisOrbiters, passive: PassiveType::RevivalPhylactery, evolved: InvincibleBastion },
        EvolutionRecipe { base: FallingLuminary, passive: PassiveType::Pyromaniac, evolved: ArmageddonStorm },
        EvolutionRecipe { base: VoidRift, passive: PassiveType::OccultPrism, evolved: SingularityCollapse },
        EvolutionRecipe { base: SacredScriptures, passive: PassiveType::ChronoHourglass, evolved: InfernalLiturgy },
        EvolutionRecipe { base: FaithBoomerang, passive: PassiveType::FortuneCoin, evolved: HeavenlyJudgment },
        EvolutionRecipe { base: CursedChalice, passive: PassiveType::PrismaticFocus, evolved: BloodDeluge },
        EvolutionRecipe { base: VampiricAura, passive: PassiveType::CrimsonHeartstone, evolved: SoulFeast },
        EvolutionRecipe { base: RunicPrism, passive: PassiveType::TwinPrism, evolved: SpatialShatter },
        EvolutionRecipe { base: AbyssalBeam, passive: PassiveType::CooldownTome, evolved: ApocalypseCascade },
        EvolutionRecipe { base: ChronoStasis, passive: PassiveType::MoonDew, evolved: InfiniteDilation },
        EvolutionRecipe { base: AstralCloak, passive: PassiveType::TitanAegis, evolved: BloodEmperorShroud },
    ]
};

pub fn evolution_for_base(kind: WeaponType) -> Option<&'static EvolutionRecipe> {
    EVOLUTION_RECIPES.iter().find(|recipe| recipe.base == kind)
}

pub fn evolution_for_weapon(kind: WeaponType) -> Option<&'static EvolutionRecipe> {
    EVOLUTION_RECIPES.iter().find(|recipe| recipe.base == kind || recipe.evolved == kind)
}

#[cfg(test)]
mod catalog_tests {
    use super::*;
    use crate::content::passives::{ALL_PASSIVES, get_passive_def};
    use crate::ecs::components::inventory::{BossInventory, PassiveSlot};

    #[test]
    fn every_recipe_uses_distinct_stable_ids_and_the_playable_threshold() {
        let mut weapon_ids = std::collections::HashSet::new();
        let mut passive_ids = std::collections::HashSet::new();
        for kind in ALL_PASSIVES {
            assert_eq!(get_passive_def(kind).kind, kind);
            assert!(passive_ids.insert(crate::ai::sensors::passive_type_to_index(kind)));
        }
        for recipe in EVOLUTION_RECIPES {
            for (kind, evolved) in [(recipe.base, false), (recipe.evolved, true)] {
                let def = get_weapon_def(kind);
                assert_eq!((def.kind, def.is_evolution), (kind, evolved));
                assert!(weapon_ids.insert(crate::ai::sensors::weapon_type_to_index(kind)));
            }
            assert!(ALL_PASSIVES.contains(&recipe.passive));
            let mut inventory = BossInventory::new();
            inventory.weapons[0] = get_weapon_def(recipe.base).initial_slot();
            inventory.passives.push(PassiveSlot { kind: recipe.passive, level: 1 });
            inventory.weapons[0].level = EvolutionRecipe::WEAPON_LEVEL - 1;
            assert_eq!(inventory.can_evolve(0), None);
            inventory.weapons[0].level += 1;
            assert_eq!(inventory.can_evolve(0), Some(recipe.evolved));
            inventory.passives.clear();
            assert_eq!(inventory.can_evolve(0), None);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkillDelivery {
    /// Ненаправленные: орбитали, сферы вокруг босса, ауры, пульсации, радиусные эффекты
    NonDirectional,
    /// Направленные на существо или объект: снаряды и направленные атаки в цель
    TargetedEntity,
}

impl SkillDelivery {
    pub fn name_ru(&self) -> &'static str {
        match self {
            SkillDelivery::NonDirectional => "Ненаправленный (вокруг босса)",
            SkillDelivery::TargetedEntity => "Направленный (на существо/объект)",
        }
    }
}

pub struct WeaponDefinition {
    pub kind: WeaponType,
    pub name: &'static str,
    pub description: &'static str,
    pub base_damage: f32,
    pub base_cooldown: f32,
    pub damage_type: DamageType,
    pub is_evolution: bool,
    pub delivery: SkillDelivery,
}

pub fn get_weapon_def(kind: WeaponType) -> WeaponDefinition {
    match kind {
        WeaponType::WindBlade => WeaponDefinition {
            kind,
            name: "Клинок Ветра",
            description: "Разрезает воздух, запуская клинки во врагов вокруг",
            base_damage: 25.0,
            base_cooldown: 1.1,
            damage_type: DamageType::Physical,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::BladeSquall => WeaponDefinition {
            kind,
            name: "Шквал Лезвий (ЭВОЛЮЦИЯ)",
            description: "Непрерывный вихрь лезвий, вращающийся вокруг босса",
            base_damage: 60.0,
            base_cooldown: 0.35,
            damage_type: DamageType::Physical,
            is_evolution: true,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::FireAura => WeaponDefinition {
            kind,
            name: "Огненная Аура",
            description: "Периодические волны жара, поджигающие всех вокруг",
            base_damage: 18.0,
            base_cooldown: 0.8,
            damage_type: DamageType::Fire,
            is_evolution: false,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::NetherBlaze => WeaponDefinition {
            kind,
            name: "Пекло Преисподней (ЭВОЛЮЦИЯ)",
            description: "Процентный урон по площади + взрыв трупов при гибели",
            base_damage: 48.0,
            base_cooldown: 0.5,
            damage_type: DamageType::Fire,
            is_evolution: true,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::ArcaneScepter => WeaponDefinition {
            kind,
            name: "Скипетр Арканы",
            description: "Быстрые стрелы тайной магии в ближайших противников",
            base_damage: 32.0,
            base_cooldown: 0.7,
            damage_type: DamageType::True,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::DeathRay => WeaponDefinition {
            kind,
            name: "Луч Смерти (ЭВОЛЮЦИЯ)",
            description: "Прожигающий лазерный луч через весь экран",
            base_damage: 95.0,
            base_cooldown: 0.4,
            damage_type: DamageType::True,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::HolyHammer => WeaponDefinition {
            kind,
            name: "Святой Молот",
            description: "Сокрушительные молоты, наносящие смертельный урон нежити",
            base_damage: 45.0,
            base_cooldown: 1.4,
            damage_type: DamageType::Holy,
            is_evolution: false,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::LightBastion => WeaponDefinition {
            kind,
            name: "Бастион Света (ЭВОЛЮЦИЯ)",
            description: "Кружащийся священный щит с вампиризмом здоровья",
            base_damage: 70.0,
            base_cooldown: 0.6,
            damage_type: DamageType::Holy,
            is_evolution: true,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::IceShards => WeaponDefinition {
            kind,
            name: "Ледяные Осколки",
            description: "Выстреливает веер ледяных шипов, замедляющих врагов",
            base_damage: 25.0,
            base_cooldown: 1.0,
            damage_type: DamageType::Ice,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::BlizzardStorm => WeaponDefinition {
            kind,
            name: "Ледниковая Буря (ЭВОЛЮЦИЯ)",
            description: "Ледяной шторм, полностью замораживающий орды врагов",
            base_damage: 55.0,
            base_cooldown: 0.5,
            damage_type: DamageType::Ice,
            is_evolution: true,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::PoisonOrbs => WeaponDefinition {
            kind,
            name: "Чумные Сферы",
            description: "Ядовитые сферы, оставляющие токсичные разъедающие лужи",
            base_damage: 25.0,
            base_cooldown: 1.2,
            damage_type: DamageType::Poison,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::ToxicPestilence => WeaponDefinition {
            kind,
            name: "Токсичный Мор (ЭВОЛЮЦИЯ)",
            description: "Цепное заражение: взрывы спор при смерти отравленных врагов",
            base_damage: 42.0,
            base_cooldown: 0.6,
            damage_type: DamageType::Poison,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::ExecutionerAxe => WeaponDefinition {
            kind,
            name: "Топор Палача",
            description: "Тяжелый топор, летящий по спирали и пробивающий строй",
            base_damage: 42.0,
            base_cooldown: 1.3,
            damage_type: DamageType::Physical,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::WhirlwindCleaver => WeaponDefinition {
            kind,
            name: "Вихревой Секач (ЭВОЛЮЦИЯ)",
            description: "Круговой рассекающий смерч с критическими ударами",
            base_damage: 85.0,
            base_cooldown: 0.5,
            damage_type: DamageType::Physical,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::CelestialBow => WeaponDefinition {
            kind,
            name: "Небесный Лук",
            description: "Стрелы света, пронзающие врагов на огромной дистанции",
            base_damage: 32.0,
            base_cooldown: 0.85,
            damage_type: DamageType::Holy,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::StarfallBarrage => WeaponDefinition {
            kind,
            name: "Звездопадный Залп (ЭВОЛЮЦИЯ)",
            description: "Ливень сияющих комет по всей площади арены",
            base_damage: 75.0,
            base_cooldown: 0.45,
            damage_type: DamageType::Holy,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::ThunderOrb => WeaponDefinition {
            kind,
            name: "Грозовая Сфера",
            description: "Электрический шар, бьющий разрядами по ближайшим мобам",
            base_damage: 50.0,
            base_cooldown: 1.5,
            damage_type: DamageType::True,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::ThunderstormWrath => WeaponDefinition {
            kind,
            name: "Гнев Грозы (ЭВОЛЮЦИЯ)",
            description: "Непрерывные удары молний с неба, оглушающие толпу",
            base_damage: 65.0,
            base_cooldown: 0.4,
            damage_type: DamageType::True,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::BloodDaggers => WeaponDefinition {
            kind,
            name: "Кровавые Кинжалы",
            description: "Серия быстрых кинжалов, пронзающих врагов и структуры",
            base_damage: 24.0,
            base_cooldown: 0.65,
            damage_type: DamageType::Physical,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::BloodHarvest => WeaponDefinition {
            kind,
            name: "Кровавая Жатва (ЭВОЛЮЦИЯ)",
            description: "Веер кровавых лезвий, притягивающий сферы душ",
            base_damage: 58.0,
            base_cooldown: 0.35,
            damage_type: DamageType::Physical,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::SingularityOrb => WeaponDefinition {
            kind,
            name: "Гравитационная Сфера",
            description: "Черная дыра, засасывающая существ и наносящая периодический урон",
            base_damage: 38.0,
            base_cooldown: 1.4,
            damage_type: DamageType::True,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::EventHorizon => WeaponDefinition {
            kind,
            name: "Горизонт Событий (ЭВОЛЮЦИЯ)",
            description: "Колоссальная червоточина, расщепляющая орды цепными молниями",
            base_damage: 88.0,
            base_cooldown: 0.7,
            damage_type: DamageType::True,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::ChainFrost => WeaponDefinition {
            kind,
            name: "Цепной Ледяной Шар",
            description: "Прыгающая сфера, скачущая между целями и замораживающая врагов",
            base_damage: 30.0,
            base_cooldown: 1.1,
            damage_type: DamageType::Ice,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::AbsoluteZero => WeaponDefinition {
            kind,
            name: "Абсолютный Ноль (ЭВОЛЮЦИЯ)",
            description: "Каскад ледяных сфер с бесконечными отскоками",
            base_damage: 68.0,
            base_cooldown: 0.5,
            damage_type: DamageType::Ice,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::BrimstoneRay => WeaponDefinition {
            kind,
            name: "Кровавый Гиперлуч",
            description: "Поток инфернальной плазмы, выжигающий широкую полосу",
            base_damage: 42.0,
            base_cooldown: 1.2,
            damage_type: DamageType::Fire,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::InfernalCataclysm => WeaponDefinition {
            kind,
            name: "Инфернальный Катаклизм (ЭВОЛЮЦИЯ)",
            description: "Вращающийся крест из 4 плазменных лучей, испепеляющий всё вокруг",
            base_damage: 96.0,
            base_cooldown: 0.6,
            damage_type: DamageType::Fire,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::MissileSwarm => WeaponDefinition {
            kind,
            name: "Рой Микроракет",
            description: "Залп самонаводящихся микроракет по плотным скоплениям монстров",
            base_damage: 34.0,
            base_cooldown: 0.9,
            damage_type: DamageType::Physical,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::DoomsdayBarrage => WeaponDefinition {
            kind,
            name: "Осада Судного Дня (ЭВОЛЮЦИЯ)",
            description: "Ураганный залп кассетных ракет с разрушительными взрывами",
            base_damage: 78.0,
            base_cooldown: 0.42,
            damage_type: DamageType::Physical,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::ChainLightning => WeaponDefinition {
            kind,
            name: "Цепная Молния",
            description: "Разряд чистой энергии, прыгающий по цепочке из 8 противников",
            base_damage: 36.0,
            base_cooldown: 1.0,
            damage_type: DamageType::True,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::StormGodWrath => WeaponDefinition {
            kind,
            name: "Гнев Буревестника (ЭВОЛЮЦИЯ)",
            description: "Каскадный шторм ветвящихся молний, ионизирующий всё поле боя",
            base_damage: 82.0,
            base_cooldown: 0.45,
            damage_type: DamageType::True,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::DivineBell => WeaponDefinition {
            kind,
            name: "Священный Колокол",
            description: "Низкочастотный звон, раскалывающий строй и отбрасывающий монстров",
            base_damage: 55.0,
            base_cooldown: 1.8,
            damage_type: DamageType::Holy,
            is_evolution: false,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::CathedralAura => WeaponDefinition {
            kind,
            name: "Великий Благовест (ЭВОЛЮЦИЯ)",
            description: "Непрерывные радиальные звуковые удары, дезинтегрирующие снаряды и врагов",
            base_damage: 86.0,
            base_cooldown: 0.6,
            damage_type: DamageType::Holy,
            is_evolution: true,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::SoulPhantoms => WeaponDefinition {
            kind,
            name: "Голодные Призраки",
            description: "Рой бесплотных духов, впивающихся в элиту и вытягивающих силу",
            base_damage: 28.0,
            base_cooldown: 1.2,
            damage_type: DamageType::True,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::BansheeWail => WeaponDefinition {
            kind,
            name: "Вопль Банши (ЭВОЛЮЦИЯ)",
            description: "Армия призраков, порождающая взрывы душ при каждом убийстве",
            base_damage: 64.0,
            base_cooldown: 0.4,
            damage_type: DamageType::True,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::AegisOrbiters => WeaponDefinition {
            kind,
            name: "Орбитальные Бастионы",
            description: "Сияющие щиты на орбите босса, отражающие контактные атаки орд",
            base_damage: 35.0,
            base_cooldown: 2.5,
            damage_type: DamageType::Physical,
            is_evolution: false,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::InvincibleBastion => WeaponDefinition {
            kind,
            name: "Несокрушимая Крепость (ЭВОЛЮЦИЯ)",
            description: "Непробиваемое силовое кольцо щитов с импульсными шоковыми волнами",
            base_damage: 72.0,
            base_cooldown: 0.35,
            damage_type: DamageType::Physical,
            is_evolution: true,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::FallingLuminary => WeaponDefinition {
            kind,
            name: "Падающее Светило",
            description: "Обрушивает пылающие метеоры с неба на дальние скопления врагов",
            base_damage: 75.0,
            base_cooldown: 2.2,
            damage_type: DamageType::Fire,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::ArmageddonStorm => WeaponDefinition {
            kind,
            name: "Шторм Армагеддона (ЭВОЛЮЦИЯ)",
            description: "Непрерывный дождь пылающих астероидов с разливом лавовых озер",
            base_damage: 110.0,
            base_cooldown: 0.7,
            damage_type: DamageType::Fire,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::VoidRift => WeaponDefinition {
            kind,
            name: "Разрыв Бездны",
            description: "Пространственный разлом, схлопывающий материю с гравитационным ударом",
            base_damage: 48.0,
            base_cooldown: 2.0,
            damage_type: DamageType::True,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::SingularityCollapse => WeaponDefinition {
            kind,
            name: "Коллапс Сверхновой (ЭВОЛЮЦИЯ)",
            description: "Цепные сингулярности, засасывающие и детонирующие целые полчища",
            base_damage: 98.0,
            base_cooldown: 0.55,
            damage_type: DamageType::True,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::SacredScriptures => WeaponDefinition {
            kind,
            name: "Орбитальный Гримуар",
            description: "Древние священные свитки непрерывно вращаются вокруг босса, отталкивая и испепеляя врагов",
            base_damage: 25.0,
            base_cooldown: 1.1,
            damage_type: DamageType::Holy,
            is_evolution: false,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::InfernalLiturgy => WeaponDefinition {
            kind,
            name: "Инфернальная Литургия (ЭВОЛЮЦИЯ)",
            description: "Непрерывный огненный хоровод священных фолиантов без пауз, создающий непробиваемый барьер",
            base_damage: 55.0,
            base_cooldown: 0.25,
            damage_type: DamageType::Fire,
            is_evolution: true,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::FaithBoomerang => WeaponDefinition {
            kind,
            name: "Клинок Веры",
            description: "Тяжелый освященный клинок-бумеранг, пробивающий врагов и возвращающийся назад с удвоенным уроном",
            base_damage: 25.0,
            base_cooldown: 1.1,
            damage_type: DamageType::Holy,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::HeavenlyJudgment => WeaponDefinition {
            kind,
            name: "Небесный Вердикт (ЭВОЛЮЦИЯ)",
            description: "Залп из 4 гигантских сияющих мечей судьбы с гарантированным критическим уроном и 100% пробитием",
            base_damage: 85.0,
            base_cooldown: 0.65,
            damage_type: DamageType::Holy,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::CursedChalice => WeaponDefinition {
            kind,
            name: "Осквернённая Чаша",
            description: "Швыряет склянки со священным алхимическим огнем, разливающиеся в пылающие лужи очищения",
            base_damage: 25.0,
            base_cooldown: 1.1,
            damage_type: DamageType::Fire,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::BloodDeluge => WeaponDefinition {
            kind,
            name: "Кровавый Потоп (ЭВОЛЮЦИЯ)",
            description: "Огромные реки кипящего святого пламени, которые стягиваются к боссу и наносят разрушительный DoT",
            base_damage: 68.0,
            base_cooldown: 0.5,
            damage_type: DamageType::Fire,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::VampiricAura => WeaponDefinition {
            kind,
            name: "Аура Вампиризма",
            description: "Постоянное кольцо темной скверны вокруг босса, высасывающее здоровье врагов",
            base_damage: 25.0,
            base_cooldown: 1.1,
            damage_type: DamageType::True,
            is_evolution: false,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::SoulFeast => WeaponDefinition {
            kind,
            name: "Пиршество Душ (ЭВОЛЮЦИЯ)",
            description: "Колоссальная аура смерти: снижает сопротивления врагов на 25% и исцеляет босса при каждом убийстве",
            base_damage: 52.0,
            base_cooldown: 0.35,
            damage_type: DamageType::True,
            is_evolution: true,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::RunicPrism => WeaponDefinition {
            kind,
            name: "Руническая Призма",
            description: "Энергетические кристаллы, рикошетящие от мобов и краев арены до 5 раз",
            base_damage: 25.0,
            base_cooldown: 1.1,
            damage_type: DamageType::Physical,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::SpatialShatter => WeaponDefinition {
            kind,
            name: "Искривление Пространства (ЭВОЛЮЦИЯ)",
            description: "Кристаллы при каждом рикошете вызывают пространственный взрыв и разлетаются на микро-осколки",
            base_damage: 75.0,
            base_cooldown: 0.45,
            damage_type: DamageType::True,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::AbyssalBeam => WeaponDefinition {
            kind,
            name: "Столп Бездны",
            description: "Широкий вертикальный луч первородной тьмы через весь экран, сокрушающий вражеские колонны",
            base_damage: 25.0,
            base_cooldown: 1.1,
            damage_type: DamageType::True,
            is_evolution: false,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::ApocalypseCascade => WeaponDefinition {
            kind,
            name: "Каскад Апокалипсиса (ЭВОЛЮЦИЯ)",
            description: "Грандиозный каскад черного солнца: замедляет мобов на 80% и наносит сокрушительный чистый урон",
            base_damage: 105.0,
            base_cooldown: 0.6,
            damage_type: DamageType::True,
            is_evolution: true,
            delivery: SkillDelivery::TargetedEntity,
        },
        WeaponType::ChronoStasis => WeaponDefinition {
            kind,
            name: "Хроно-Стазис",
            description: "Выпускает купол темпорального холода вокруг босса, замораживая врагов в абсолютный стазис",
            base_damage: 25.0,
            base_cooldown: 1.1,
            damage_type: DamageType::Ice,
            is_evolution: false,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::InfiniteDilation => WeaponDefinition {
            kind,
            name: "Бесконечная Дилатация (ЭВОЛЮЦИЯ)",
            description: "Каждые 10 секунд кольцо времени сжимает арену, срезая 35% текущего HP абсолютно всем монстрам",
            base_damage: 60.0,
            base_cooldown: 0.8,
            damage_type: DamageType::Ice,
            is_evolution: true,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::AstralCloak => WeaponDefinition {
            kind,
            name: "Астральный Саван",
            description: "Энергетический кокон из 3 щитов, поглощающий смертоносные попадания по боссу",
            base_damage: 25.0,
            base_cooldown: 1.1,
            damage_type: DamageType::Holy,
            is_evolution: false,
            delivery: SkillDelivery::NonDirectional,
        },
        WeaponType::BloodEmperorShroud => WeaponDefinition {
            kind,
            name: "Саван Кровавого Императора (ЭВОЛЮЦИЯ)",
            description: "Ограничивает любой входящий разовый урон планкой в 12 HP и взрывается 150% возмездием",
            base_damage: 80.0,
            base_cooldown: 0.4,
            damage_type: DamageType::Holy,
            is_evolution: true,
            delivery: SkillDelivery::NonDirectional,
        },
    }
}
