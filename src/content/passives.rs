use crate::ecs::components::inventory::PassiveType;

// Supply the rate and static UI copy from the same percentage without formatting on render.
macro_rules! occult_prism_bonus {
    ($percent:literal) => {
        pub const OCCULT_PRISM_HEAL_RATIO: f32 = $percent as f32 / 100.0;
        pub const OCCULT_PRISM_DESCRIPTION: &str = concat!(
            "Лечит на ", stringify!($percent), "% HP, снятых прямым попаданием снаряда по мобу.",
        );
    };
}

occult_prism_bonus!(6);
pub const OCCULT_PRISM_PROGRESSION: &str = "Доля лечения одинакова на всех уровнях.";

pub struct PassiveDefinition {
    pub kind: PassiveType,
    pub name: &'static str,
    pub description: &'static str,
}

pub const ALL_PASSIVES: [PassiveType; 37] = [
    PassiveType::SpeedGloves,
    PassiveType::GiantHeart,
    PassiveType::CooldownTome,
    PassiveType::LightArmor,
    PassiveType::FrostRing,
    PassiveType::CorrosiveFlask,
    PassiveType::CrimsonHeartstone,
    PassiveType::EagleScope,
    PassiveType::ChronoHourglass,
    PassiveType::MagnetSphere,
    PassiveType::TeslaCoil,
    PassiveType::FortuneCoin,
    PassiveType::PrismaticFocus,
    PassiveType::TitanAegis,
    PassiveType::RevivalPhylactery,
    PassiveType::ElderMageShard,
    PassiveType::DoomedBlade,
    PassiveType::OccultPrism,
    PassiveType::SolarRelic,
    PassiveType::StaticCore,
    PassiveType::ColossalEye,
    PassiveType::BlessedHeart,
    PassiveType::Pyromaniac,
    PassiveType::SoulHarvester,
    PassiveType::DivinityAura,
    PassiveType::UkuleleResonance,
    PassiveType::FateWeaver,
    PassiveType::CalamityMortar,
    PassiveType::SporeMushroom,
    PassiveType::TwinPrism,
    PassiveType::AbyssalBrazier,
    PassiveType::AbyssalCurseStone,
    PassiveType::MoonDew,
    PassiveType::GoldenSeal,
    PassiveType::TitanBloodArmor,
    PassiveType::FrenzyIchor,
    PassiveType::MartyrVanguard,
        ];

pub const ALL_LEGENDARY_RELICS: [PassiveType; 21] = [
    PassiveType::RevivalPhylactery,
    PassiveType::ElderMageShard,
    PassiveType::DoomedBlade,
    PassiveType::OccultPrism,
    PassiveType::SolarRelic,
    PassiveType::StaticCore,
    PassiveType::ColossalEye,
    PassiveType::BlessedHeart,
    PassiveType::Pyromaniac,
    PassiveType::SoulHarvester,
    PassiveType::DivinityAura,
    PassiveType::UkuleleResonance,
    PassiveType::FateWeaver,
    PassiveType::CalamityMortar,
    PassiveType::SporeMushroom,
    PassiveType::TwinPrism,
    PassiveType::AbyssalBrazier,
    PassiveType::AbyssalCurseStone,
    PassiveType::MoonDew,
    PassiveType::GoldenSeal,
    PassiveType::TitanBloodArmor,
];

pub fn is_legendary_relic(kind: PassiveType) -> bool {
    matches!(
        kind,
        PassiveType::RevivalPhylactery
            | PassiveType::ElderMageShard
            | PassiveType::DoomedBlade
            | PassiveType::OccultPrism
            | PassiveType::SolarRelic
            | PassiveType::StaticCore
            | PassiveType::ColossalEye
            | PassiveType::BlessedHeart
            | PassiveType::Pyromaniac
            | PassiveType::SoulHarvester
            | PassiveType::DivinityAura
            | PassiveType::UkuleleResonance
            | PassiveType::FateWeaver
            | PassiveType::CalamityMortar
            | PassiveType::SporeMushroom
            | PassiveType::TwinPrism
            | PassiveType::AbyssalBrazier
            | PassiveType::AbyssalCurseStone
            | PassiveType::MoonDew
            | PassiveType::GoldenSeal
            | PassiveType::TitanBloodArmor
    )
}

pub fn get_passive_def(kind: PassiveType) -> PassiveDefinition {
    match kind {
        PassiveType::SpeedGloves => PassiveDefinition {
            kind,
            name: "Перчатка Скорости",
            description: "+10% темпа атак, −8% к откату и +4% скорости бега за уровень.",
        },
        PassiveType::GiantHeart => PassiveDefinition {
            kind,
            name: "Сердце Гиганта",
            description: "+250 макс. HP и +3 HP/с регенерации за уровень.",
        },
        PassiveType::CooldownTome => PassiveDefinition {
            kind,
            name: "Фолиант Времени",
            description: "Сокращает откат оружия на 7% за уровень.",
        },
        PassiveType::LightArmor => PassiveDefinition {
            kind,
            name: "Броня Света",
            description: "+4 к броне и +6 п. п. физ. защиты за уровень, до 60% физ. защиты.",
        },
        PassiveType::FrostRing => PassiveDefinition {
            kind,
            name: "Кольцо Заморозки",
            description: "Катализатор эволюции «Ледяных Осколков».",
        },
        PassiveType::CorrosiveFlask => PassiveDefinition {
            kind,
            name: "Едкий Сосуд",
            description: "+10 п. п. к пробитию брони за уровень, до 50%.",
        },
        PassiveType::CrimsonHeartstone => PassiveDefinition {
            kind,
            name: "Багровый Сердцевик",
            description: "+15% к базовому множителю урона, +150 макс. HP и +2,5 HP/с за уровень.",
        },
        PassiveType::EagleScope => PassiveDefinition {
            kind,
            name: "Орлиный Прицел",
            description: "+20% к скорости полёта снарядов за уровень.",
        },
        PassiveType::ChronoHourglass => PassiveDefinition {
            kind,
            name: "Песочные Часы",
            description: "Катализатор эволюции «Грозовой Сферы» и «Орбитального Гримуара».",
        },
        PassiveType::MagnetSphere => PassiveDefinition {
            kind,
            name: "Сфера Притяжения",
            description: "+45 к радиусу сбора кристаллов за уровень.",
        },
        PassiveType::TeslaCoil => PassiveDefinition {
            kind,
            name: "Катушка Теслы",
            description: "+12 п. п. к шансу цепного разряда после попадания снарядом за уровень.",
        },
        PassiveType::FortuneCoin => PassiveDefinition {
            kind,
            name: "Монета Удачи",
            description: "+12 п. п. к шансу критического попадания снарядом за уровень, до 60%.",
        },
        PassiveType::PrismaticFocus => PassiveDefinition {
            kind,
            name: "Призматический Фокус",
            description: "+15% к множителю радиуса AoE за уровень.",
        },
        PassiveType::TitanAegis => PassiveDefinition {
            kind,
            name: "Черный Эгис",
            description: "+3 к броне, +4 п. п. физ. защиты и −2,5 плоского урона за уровень.",
        },
        PassiveType::RevivalPhylactery => PassiveDefinition {
            kind,
            name: "Филактерия Возрождения",
            description: "+5 к броне за уровень. Один раз восстанавливает Босса при гибели.",
        },
        PassiveType::ElderMageShard => PassiveDefinition {
            kind,
            name: "Осколок Первомага",
            description: "Добавляет единицу пробивания снарядам, +20% к радиусу AoE и −15% к откату.",
        },
        PassiveType::DoomedBlade => PassiveDefinition {
            kind,
            name: "Клинок Обречённых",
            description: "+60% к базовому множителю исходящего урона.",
        },
        PassiveType::OccultPrism => PassiveDefinition {
            kind,
            name: "Оккультная Призма",
            description: OCCULT_PRISM_DESCRIPTION,
        },
        PassiveType::SolarRelic => PassiveDefinition {
            kind,
            name: "Солнечный Венец",
            description: "Святая аура (40 урона/с до защиты). +15 п. п. к защите от огня и света за уровень.",
        },
        PassiveType::StaticCore => PassiveDefinition {
            kind,
            name: "Громовой Молот",
            description: "Добавляет 25 п. п. к шансу цепного разряда снаряда и повышает его число прыжков до 6.",
        },
        PassiveType::ColossalEye => PassiveDefinition {
            kind,
            name: "Око Колосса",
            description: "+80% к общему множителю урона, +25% к откату. Снаряды получают двойной урон, +50% к радиусу и 99 единиц пробивания.",
        },
        PassiveType::BlessedHeart => PassiveDefinition {
            kind,
            name: "Благословенное Сердце",
            description: "+150 макс. HP за уровень, +35% к общему множителю урона и самонаведение снарядов.",
        },
        PassiveType::Pyromaniac => PassiveDefinition {
            kind,
            name: "Сердце Пироманта",
            description: "Лечит на 8% HP, снятых прямым попаданием огненного снаряда по мобу.",
        },
        PassiveType::SoulHarvester => PassiveDefinition {
            kind,
            name: "Жатва Душ",
            description: "20% шанс призыва духа при убийстве моба владельцем.",
        },
        PassiveType::DivinityAura => PassiveDefinition {
            kind,
            name: "Аура Божественности",
            description: "Снаряды владельца снимают с мобов в радиусе 52 до 35 HP в секунду.",
        },
        PassiveType::UkuleleResonance => PassiveDefinition {
            kind,
            name: "Электрическая Лира",
            description: "25% шанс отдельного цепного разряда с четырьмя прыжками после попадания снарядом.",
        },
        PassiveType::FateWeaver => PassiveDefinition {
            kind,
            name: "Ткач Судьбы",
            description: "Колесо Фортуны: все шансы срабатывания эффектов бросаются дважды в пользу босса.",
        },
        PassiveType::CalamityMortar => PassiveDefinition {
            kind,
            name: "Мортира Бедствия",
            description: "Прямые попадания снарядов создают взрыв радиусом 55 с 50% урона снаряда до защиты.",
        },
        PassiveType::SporeMushroom => PassiveDefinition {
            kind,
            name: "Споровый Мицелий",
            description: "После 0,4 с покоя лечит Босса и союзников. За уровень даёт 18 HP/с и 1,5% от максимального HP владельца в секунду.",
        },
        PassiveType::TwinPrism => PassiveDefinition {
            kind,
            name: "Призма Удвоения",
            description: "Увеличивает число снарядов для поддерживаемых атак.",
        },
        PassiveType::AbyssalBrazier => PassiveDefinition {
            kind,
            name: "Жаровня Бездны",
            description: "+20% к множителю радиуса AoE за уровень.",
        },
        PassiveType::AbyssalCurseStone => PassiveDefinition {
            kind,
            name: "Проклятый Камень Бездны",
            description: "+35% к множителю XP с мобов за уровень и +25% к общему множителю урона. При улучшении текущий порог XP снижается на 10%.",
        },
        PassiveType::MoonDew => PassiveDefinition {
            kind,
            name: "Лунная Роса",
            description: "+3 HP/с и +12 п. п. к защите от яда и холода за уровень. При улучшении лечит 60 HP.",
        },
        PassiveType::GoldenSeal => PassiveDefinition {
            kind,
            name: "Имперская Печать",
            description: "+20% к общему множителю урона, +10 п. п. к шансу крита и +35 к радиусу сбора. За уровень добавляет 100 макс. HP и 35 к радиусу сбора.",
        },
        PassiveType::TitanBloodArmor => PassiveDefinition {
            kind,
            name: "Доспех Кровавого Титана",
            description: "+3 к броне, +5 п. п. физ. защиты и −3,5 плоского урона за уровень. +20% к базовому множителю урона.",
        },
        PassiveType::FrenzyIchor => PassiveDefinition {
            kind,
            name: "Ихор Неистовства",
            description: "За уровень даёт до +10% к базовому множителю урона, +12% к темпу атаки и +7,5 HP/с пропорционально потерянному HP.",
        },
        PassiveType::MartyrVanguard => PassiveDefinition {
            kind,
            name: "Авангард Мучеников",
            description: "До +12% скорости за уровень по потерянному HP союзника. Убийство моба лечит владельца на 1,5 HP за уровень.",
        },
    }
}
