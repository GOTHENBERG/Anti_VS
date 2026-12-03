use crate::content::mobs::{SquadConfig, get_squad_config};
use std::sync::LazyLock;

pub(super) const SUMMON_KEYS: [&str; 8] = ["[Q]", "[W]", "[E]", "[R]", "[A]", "[S]", "[D]", "[F]"];
pub(super) const ALTAR_KEYS: [&str; 8] = [
    "Ctrl+Q", "Ctrl+W", "Ctrl+E", "Ctrl+R", "Ctrl+A", "Ctrl+S", "Ctrl+D", "Ctrl+F",
];

pub(super) struct SquadCard {
    pub(super) config: SquadConfig,
    pub(super) unlock_label: String,
    pub(super) cost_label: String,
    pub(super) altar_cost: f32,
    pub(super) altar_cost_label: String,
}

// Card prices and thresholds come from the content catalog and stay fixed for the match.
static SQUAD_CARDS: LazyLock<[SquadCard; 18]> = LazyLock::new(|| {
    std::array::from_fn(|index| {
        let tier = (index + 1) as u8;
        let config = get_squad_config(tier);
        let altar_cost = crate::content::structures::altar_cost(tier);
        SquadCard {
            unlock_label: format!("{:.0}", config.unlock_spent_threshold),
            cost_label: format!("{:.0}", config.cost),
            altar_cost,
            altar_cost_label: format!("{altar_cost:.0}"),
            config,
        }
    })
});

pub(super) fn page_cards(page: u8) -> &'static [SquadCard] {
    SQUAD_CARDS
        .chunks(SUMMON_KEYS.len())
        .nth(usize::from(page))
        .unwrap_or(&[])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squad_pages_match_the_catalog_and_leave_unused_hero_keys_empty() {
        assert_eq!(
            [
                page_cards(0).len(),
                page_cards(1).len(),
                page_cards(2).len()
            ],
            [8, 8, 2]
        );
        assert!(page_cards(3).is_empty());
        assert!(page_cards(u8::MAX).is_empty());
        for (index, card) in (0..=2).flat_map(page_cards).enumerate() {
            let tier = (index + 1) as u8;
            let expected = get_squad_config(tier);
            assert_eq!(card.config.tier, tier);
            assert_eq!(card.cost_label, format!("{:.0}", expected.cost));
            assert_eq!(
                card.unlock_label,
                format!("{:.0}", expected.unlock_spent_threshold)
            );
            if tier <= crate::content::structures::MAX_ALTAR_TIER {
                assert_eq!(
                    card.altar_cost_label,
                    format!("{:.0}", crate::content::structures::altar_cost(tier))
                );
            }
        }
    }
}
