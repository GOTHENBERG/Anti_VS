//! The batch limit is a purchase cap, not just a spawn cap.
use anti_vs_sim::authority::execute_command_with_presentation as apply;
use anti_vs_sim::content::mobs::get_squad_config;
use anti_vs_sim::ecs::world::World;
use anti_vs_sim::presentation::{AudioEvent, PresentationEvent, PresentationSink};
use anti_vs_sim::protocol::commands::Command;

#[derive(Default)]
struct Sounds(Vec<AudioEvent>);
impl PresentationSink for Sounds {
    fn enabled(&self) -> bool {
        true
    }
    fn emit(&mut self, event: PresentationEvent<'_>) {
        if let PresentationEvent::Audio(sound) = event {
            self.0.push(sound);
        }
    }
}

fn scene(credit: f32, spent: f32) -> World {
    let mut w = World::seeded(217, true);
    w.directors.points[0] = credit;
    w.directors.total_points_spent[0] = spent;
    w
}

#[test]
fn shift_debits_only_committed_squads() {
    for tier in 1..=18 {
        let cfg = get_squad_config(tier);
        for budget in [0_usize, 1, 49, 50, 51, 52] {
            // The fractional remainder must survive every transaction.
            let credit = budget as f32 * cfg.cost + 0.5;
            let mut batch = scene(credit, cfg.unlock_spent_threshold);
            let mut singles = scene(credit, cfg.unlock_spent_threshold);
            let director_id = batch.directors.id[0];
            let mut sound = Sounds::default();
            apply(
                &mut sound,
                &mut batch,
                Command::SpawnSquadMax { director_id, tier },
            );
            let count = budget.min(if tier >= 17 { 1 } else { 50 });
            let mut single_sounds = Sounds::default();
            for _ in 0..count {
                apply(
                    &mut single_sounds,
                    &mut singles,
                    Command::SpawnSquad { director_id, tier },
                );
            }
            let paid = count as f32 * cfg.cost;
            let actual = batch.directors.row(0);
            assert_eq!(batch.mobs.len(), count * cfg.count);
            assert_eq!(actual.total_mobs_spawned, batch.mobs.len());
            assert_eq!(actual.points, credit - paid, "tier {tier} budget {budget}");
            assert_eq!(actual.total_points_spent, cfg.unlock_spent_threshold + paid);
            assert_eq!(actual.income_rate, singles.directors.income_rate[0]);
            assert_eq!(actual.hero_cooldown, singles.directors.hero_cooldown[0]);
            assert_eq!(
                batch.simulation_rng_preview(),
                singles.simulation_rng_preview()
            );
            assert_eq!(
                batch.mobs.visible().positions(),
                singles.mobs.visible().positions()
            );
            assert_eq!(single_sounds.0.len(), count);
            assert_eq!(sound.0, &single_sounds.0[..count.min(1)]);
        }
    }
}

#[test]
fn refused_shift_never_charges_or_plays() {
    for (tier, director_id) in [
        (0, 1),
        (19, 1),
        (255, 1),
        (1, 255),
        (2, 1),
        (16, 1),
        (17, 1),
        (18, 1),
    ] {
        let mut w = scene(100_000., 0.);
        w.directors.hero_cooldown[0] = 3.;
        let income = w.directors.income_rate[0];
        let rng = w.simulation_rng_preview();
        let mut sound = Sounds::default();
        apply(
            &mut sound,
            &mut w,
            Command::SpawnSquadMax { director_id, tier },
        );
        assert_eq!(w.directors.points[0], 100_000.);
        assert_eq!(w.directors.total_points_spent[0], 0.);
        assert_eq!(w.directors.income_rate[0], income);
        assert!(w.mobs.is_empty() && sound.0.is_empty());
        assert_eq!(w.simulation_rng_preview(), rng);
    }
}
