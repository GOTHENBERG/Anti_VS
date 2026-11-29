use std::cell::RefCell;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    Movement,
    MobLoop,
    SpatialBeforeMovement,
    SpatialAfterMovement,
    SpatialRepair,
    GridQuery,
    Skills,
    DensitySplat,
    DensityBlur,
    DensitySat,
    Homing,
    Xpbd,
    SoulLinkDamage,
    GemMerge,
    Spawn,
    StructureQueries,
    BossSensors,
    DirectorSensors,
    PolicyClone,
}

impl Section {
    pub(crate) const ALL: [Self; Self::COUNT] = [
        Self::Movement, Self::MobLoop, Self::SpatialBeforeMovement, Self::SpatialAfterMovement,
        Self::SpatialRepair, Self::GridQuery, Self::Skills, Self::DensitySplat, Self::DensityBlur,
        Self::DensitySat, Self::Homing, Self::Xpbd, Self::SoulLinkDamage, Self::GemMerge, Self::Spawn,
        Self::StructureQueries, Self::BossSensors, Self::DirectorSensors, Self::PolicyClone,
    ];
    const COUNT: usize = Self::PolicyClone as usize + 1;

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Movement => "movement",
            Self::MobLoop => "mob_loop",
            Self::SpatialBeforeMovement => "spatial_before_movement",
            Self::SpatialAfterMovement => "spatial_after_movement",
            Self::SpatialRepair => "spatial_repair",
            Self::GridQuery => "grid_queries",
            Self::Skills => "weapon_skills",
            Self::DensitySplat => "density_splat",
            Self::DensityBlur => "density_blur",
            Self::DensitySat => "density_sat",
            Self::Homing => "homing",
            Self::Xpbd => "xpbd",
            Self::SoulLinkDamage => "soul_link_damage",
            Self::GemMerge => "gem_merge",
            Self::Spawn => "spawn",
            Self::StructureQueries => "structure_queries",
            Self::BossSensors => "boss_sensors",
            Self::DirectorSensors => "director_sensors",
            Self::PolicyClone => "policy_clone",
        }
    }
}

#[derive(Default)]
pub(crate) struct Sample {
    elapsed: [Duration; Section::COUNT],
    calls: [u64; Section::COUNT],
}

impl Sample {
    pub(crate) fn duration(&self, section: Section) -> Duration {
        self.elapsed[section as usize]
    }

    pub(crate) fn calls(&self, section: Section) -> u64 {
        self.calls[section as usize]
    }
}

thread_local! {
    static ACTIVE: RefCell<Option<Capture>> = const { RefCell::new(None) };
}

struct Capture {
    mask: u64,
    sample: Sample,
}

pub(crate) struct Timer {
    start: Option<Instant>,
    section: Section,
}

pub(crate) fn scope(section: Section) -> Timer {
    let collecting = ACTIVE.with(|active| {
        active.borrow().as_ref().is_some_and(|capture| capture.mask & (1 << section as usize) != 0)
    });
    Timer { start: collecting.then(Instant::now), section }
}

impl Drop for Timer {
    fn drop(&mut self) {
        if let Some(start) = self.start {
            let elapsed = start.elapsed();
            ACTIVE.with(|active| {
                if let Some(capture) = active.borrow_mut().as_mut() {
                    let sample = &mut capture.sample;
                    sample.elapsed[self.section as usize] += elapsed;
                    sample.calls[self.section as usize] += 1;
                }
            });
        }
    }
}

/// Capture inclusive time for the calling thread. A timer surrounding a Rayon
/// call includes time waiting for its workers. Worker-local timers are excluded.
pub(crate) fn measure<T>(run: impl FnOnce() -> T) -> (T, Sample) {
    measure_mask(u64::MAX, run)
}

pub(crate) fn measure_section<T>(section: Section, run: impl FnOnce() -> T) -> (T, Sample) {
    measure_mask(1 << section as usize, run)
}

fn measure_mask<T>(mask: u64, run: impl FnOnce() -> T) -> (T, Sample) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            ACTIVE.with(|active| { active.take(); });
        }
    }

    ACTIVE.with(|active| {
        assert!(active.borrow().is_none(), "timing captures cannot be nested");
        *active.borrow_mut() = Some(Capture { mask, sample: Sample::default() });
    });
    let _reset = Reset;
    let result = run();
    let capture = ACTIVE.with(|active| active.take()).expect("active timing capture");
    (result, capture.sample)
}
