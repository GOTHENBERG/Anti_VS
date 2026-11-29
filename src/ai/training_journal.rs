use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::checkpoint::content_hash_hex;

pub(super) const FORMAT_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "roster", content = "index", rename_all = "snake_case")]
pub(super) enum AgentRef {
    Population(usize),
    HallOfFame(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Pairing {
    pub boss: AgentRef,
    pub director: AgentRef,
    pub seed: u64,
    pub count_for_boss: bool,
    pub count_for_director: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct IslandImport {
    pub island: String,
    pub generation: usize,
    pub boss_hash: String,
    pub director_hash: String,
    pub boss_hof_index: usize,
    pub director_hof_index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct RunRules {
    pub run_seed: u64,
    pub generations: usize,
    pub base_generation: u32,
    pub population_size: usize,
    pub initial_reset: bool,
    pub matches_per_agent: usize,
    pub boss_count: usize,
    pub fixed_cap_ticks: Option<u32>,
    pub sim_hz: u32,
    pub boss_decision_ticks: u32,
    pub director_decision_ticks: u32,
    pub model_format_version: u32,
    pub fitness_rules_version: u32,
    pub sensor_schema_version: u32,
    pub sensor_schema_dim: usize,
    pub island_migrate_every: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct RosterHashes {
    population: Vec<String>,
    hall_of_fame: Vec<String>,
}

impl RosterHashes {
    pub fn capture<T: Serialize>(population: &[T], hall_of_fame: &[T]) -> io::Result<Self> {
        fn hashes<T: Serialize>(models: &[T]) -> io::Result<Vec<String>> {
            models.iter().map(|model| {
                let bytes = serde_json::to_vec(model).map_err(io::Error::other)?;
                Ok(content_hash_hex(&bytes))
            }).collect()
        }

        Ok(Self {
            population: hashes(population)?,
            hall_of_fame: hashes(hall_of_fame)?,
        })
    }

    fn resolve(&self, agent: AgentRef) -> Option<&str> {
        match agent {
            AgentRef::Population(index) => self.population.get(index),
            AgentRef::HallOfFame(index) => self.hall_of_fame.get(index),
        }.map(String::as_str)
    }

    fn valid(&self, population_size: usize) -> bool {
        self.population.len() == population_size
            && !self.hall_of_fame.is_empty()
            && self.population.iter().chain(&self.hall_of_fame).all(|hash| valid_hash(hash))
    }
}

fn valid_hash(hash: &str) -> bool {
    hash.strip_prefix("0x").is_some_and(|digits| {
        digits.len() == 16 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct GenerationJournal {
    pub format_version: u32,
    pub config: RunRules,
    pub island_name: String,
    pub round: usize,
    pub generation: u32,
    pub effective_cap_ticks: u32,
    pub boss_sigma: f32,
    pub director_sigma: f32,
    pub bosses: RosterHashes,
    pub directors: RosterHashes,
    pub pairings: Vec<Pairing>,
    pub island_imports: Vec<IslandImport>,
    pub complete: bool,
}

impl GenerationJournal {
    fn validate(&self) -> io::Result<()> {
        if self.format_version != FORMAT_VERSION {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "Неподдерживаемая версия журнала обучения"));
        }

        let rules = self.config;
        let generation = u32::try_from(self.round).ok()
            .and_then(|round| rules.base_generation.checked_add(round));
        let expected_matches = rules.matches_per_agent.checked_add(2)
            .and_then(|per_agent| per_agent.checked_mul(rules.population_size));
        if self.round == 0 || self.round > rules.generations
            || generation != Some(self.generation)
            || expected_matches != Some(self.pairings.len())
            || rules.population_size < 3 || rules.matches_per_agent == 0 || rules.boss_count == 0
            || self.effective_cap_ticks == 0 || rules.sim_hz == 0
            || rules.boss_decision_ticks == 0 || rules.director_decision_ticks == 0
            || rules.fixed_cap_ticks.is_some_and(|cap| cap != self.effective_cap_ticks)
            || !self.bosses.valid(rules.population_size) || !self.directors.valid(rules.population_size)
            || (!self.complete && !self.island_imports.is_empty())
            || self.island_imports.iter().any(|import| !valid_hash(&import.boss_hash) || !valid_hash(&import.director_hash))
            || self.pairings.iter().any(|pair| {
                self.bosses.resolve(pair.boss).is_none()
                    || self.directors.resolve(pair.director).is_none()
                    || pair.count_for_boss != matches!(pair.boss, AgentRef::Population(_))
                    || pair.count_for_director != matches!(pair.director, AgentRef::Population(_))
                    || !(pair.count_for_boss || pair.count_for_director)
            })
        {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Повреждён состав матчей журнала обучения"));
        }
        Ok(())
    }
}

pub(super) struct RunJournal {
    directory: PathBuf,
}

impl RunJournal {
    pub fn create(root: &Path, run_seed: u64) -> io::Result<Self> {
        let journals = root.join("training_journals");
        fs::create_dir_all(&journals).map_err(|error| context(&journals, error))?;
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).map_err(io::Error::other)?.as_nanos();
        let directory = journals.join(format!("seed-{run_seed:016x}-{}-{nonce}", std::process::id()));
        fs::create_dir(&directory).map_err(|error| context(&directory, error))?;
        println!("[ЖУРНАЛ] {}", directory.display());
        Ok(Self { directory })
    }

    pub fn save(&self, journal: &GenerationJournal) -> io::Result<()> {
        let path = self.directory.join(format!("generation-{:08}.json", journal.generation));
        journal.validate().map_err(|error| context(&path, error))?;
        let bytes = serde_json::to_vec(journal).map_err(io::Error::other)?;
        crate::core::atomic_file::write(&path, &bytes).map_err(|error| context(&path, error))
    }
}

fn context(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

/// Exports the exact composition, including repeated seeds and the paired model identities.
pub(crate) fn export_schedule(path: &Path, mut out: impl Write) -> io::Result<()> {
    let file = File::open(path).map_err(|error| context(path, error))?;
    let journal: GenerationJournal = serde_json::from_reader(BufReader::new(file))
        .map_err(|error| context(path, io::Error::new(io::ErrorKind::InvalidData, error)))?;
    journal.validate().map_err(|error| context(path, error))?;
    writeln!(out, "run_seed,generation,complete,match_index,match_seed,cap_ticks,sim_hz,boss_count,boss_decision_ticks,director_decision_ticks,fitness_rules_version,boss_roster,boss_index,boss_hash,director_roster,director_index,director_hash,count_for_boss,count_for_director")?;

    fn roster_and_index(agent: AgentRef) -> (&'static str, usize) {
        match agent {
            AgentRef::Population(index) => ("population", index),
            AgentRef::HallOfFame(index) => ("hall_of_fame", index),
        }
    }

    for (index, pair) in journal.pairings.iter().enumerate() {
        let (boss_roster, boss_index) = roster_and_index(pair.boss);
        let (director_roster, director_index) = roster_and_index(pair.director);
        let boss_hash = journal.bosses.resolve(pair.boss).expect("validated boss reference");
        let director_hash = journal.directors.resolve(pair.director).expect("validated director reference");
        writeln!(
            out, "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            journal.config.run_seed, journal.generation, journal.complete, index,
            pair.seed, journal.effective_cap_ticks, journal.config.sim_hz, journal.config.boss_count,
            journal.config.boss_decision_ticks, journal.config.director_decision_ticks,
            journal.config.fitness_rules_version, boss_roster, boss_index, boss_hash,
            director_roster, director_index, director_hash, pair.count_for_boss, pair.count_for_director,
        )?;
    }
    out.flush()
}
