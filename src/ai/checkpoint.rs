use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::atomic_file;

use super::models::{BossModel, DirectorModel, MODEL_FORMAT_VERSION};
use super::trainer::GenerationManifest;

const POINTER: &str = "current_generation";
const BACKUP_POINTER: &str = "previous_generation";
const LEGACY_SLOT: &str = "legacy";
const MANIFEST: &str = "generation_manifest.json";
const BOSS: &str = "boss_policy.json";
const DIRECTOR: &str = "director_policy.json";
const STATS: &str = "training_log.json";
const REPORT: &str = "control_league_report.json";
static NEXT_PUBLICATION_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub(super) enum LoadError {
    Absent(PathBuf),
    Corrupt(PathBuf, String),
    Incompatible(PathBuf, &'static str),
    Io(PathBuf, io::Error),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absent(path) => write!(f, "файлы моделей отсутствуют в {}", path.display()),
            Self::Corrupt(path, detail) => write!(f, "повреждённые данные {} — {detail}", path.display()),
            Self::Incompatible(path, detail) => write!(f, "несовместимые данные {} — {detail}", path.display()),
            Self::Io(path, error) => write!(f, "ошибка доступа к {} — {error}", path.display()),
        }
    }
}

impl std::error::Error for LoadError {}

pub(super) struct LoadedModels {
    pub boss: Option<BossModel>,
    pub director: Option<DirectorModel>,
    pub manifest: Option<GenerationManifest>,
    pub recovery: Option<LoadError>,
}

impl LoadedModels {
    fn complete(&self) -> bool {
        self.boss.is_some() && self.director.is_some()
    }

    fn verified_pair(&self) -> bool {
        self.complete() && self.manifest.is_some()
    }
}

pub(crate) fn content_hash_hex(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf29ce484222325u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    format!("{hash:#018x}")
}

pub(super) fn publish(
    root: &Path,
    manifest: &GenerationManifest,
    boss: &[u8],
    director: &[u8],
    stats: Option<&[u8]>,
    report: Option<&[u8]>,
) -> io::Result<PathBuf> {
    let generation = stage(root, manifest, boss, director, stats, report)?;
    activate(root, &generation)?;
    Ok(generation)
}

fn stage(
    root: &Path,
    manifest: &GenerationManifest,
    boss: &[u8],
    director: &[u8],
    stats: Option<&[u8]>,
    report: Option<&[u8]>,
) -> io::Result<PathBuf> {
    let generations = root.join("generations");
    fs::create_dir_all(&generations)?;
    if let Some(parent) = root.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        atomic_file::sync_directory(parent)?;
    }
    atomic_file::sync_directory(root)?;
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).map_err(io::Error::other)?.as_nanos();
    let sequence = NEXT_PUBLICATION_ID.fetch_add(1, Ordering::Relaxed);
    let name = format!("g{}-{}-{nonce}-{sequence}", manifest.generation_id, std::process::id());
    let dir = generations.join(name);
    fs::create_dir(&dir)?;

    let mut manifest = manifest.clone();
    manifest.training_stats_hash = stats.map(content_hash_hex);
    manifest.report_hash = report.map(content_hash_hex);
    for (file, bytes) in [(BOSS, Some(boss)), (DIRECTOR, Some(director)), (STATS, stats), (REPORT, report)] {
        if let Some(bytes) = bytes {
            atomic_file::write(&dir.join(file), bytes)?;
        }
    }
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)?;
    atomic_file::write(&dir.join(MANIFEST), &manifest_bytes)?;
    read_verified(&dir).map_err(io::Error::other)?;
    atomic_file::sync_directory(&generations)?;
    Ok(dir)
}

fn activate(root: &Path, generation: &Path) -> io::Result<()> {
    let _lock = atomic_file::exclusive_lock(&root.join(".publication.lock"))?;
    let pointer = root.join(POINTER);
    let backup_path = root.join(BACKUP_POINTER);
    let old_pointer = read_optional(&pointer).map_err(io::Error::other)?;
    let old_backup = read_optional(&backup_path).map_err(io::Error::other)?;
    let (current, previous) = old_pointer.as_deref().map_or((None, None), pointer_slots);
    let backup = old_backup.as_deref().and_then(|bytes| pointer_slots(bytes).0);
    let previous = [current, previous, backup, Some(LEGACY_SLOT)].into_iter().flatten().find(|name| {
        read_slot(root, name).is_ok_and(|models| models.verified_pair())
    });
    let name = generation.file_name().and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::other("имя поколения не представимо в UTF-8"))?;
    let new_pointer = match previous {
        Some(previous) => {
            atomic_file::write(&backup_path, format!("{previous}\n").as_bytes())?;
            format!("{name}\n{previous}\n")
        }
        None => format!("{name}\n"),
    };
    atomic_file::write(&pointer, new_pointer.as_bytes())
}

/// A reader takes one pointer snapshot, then opens only immutable files.
pub(super) fn load(root: &Path) -> Result<LoadedModels, LoadError> {
    let pointer = root.join(POINTER);
    let attempt = read_optional(&pointer).and_then(|data| match data {
        Some(bytes) => load_pointer(root, &pointer, &bytes),
        None => load_legacy(root),
    });
    match attempt {
        Ok(mut models) => {
            if !models.complete() && models.recovery.is_some()
                && let Some(mut backup) = load_backup(root)
            {
                backup.recovery = models.recovery.take();
                return Ok(backup);
            }
            Ok(models)
        }
        Err(error) => match load_backup(root) {
            Some(mut backup) => {
                backup.recovery = Some(error);
                Ok(backup)
            }
            None => Err(error),
        },
    }
}

fn load_backup(root: &Path) -> Option<LoadedModels> {
    let bytes = read_optional(&root.join(BACKUP_POINTER)).ok()??;
    read_slot(root, pointer_slots(&bytes).0?).ok().filter(LoadedModels::verified_pair)
}

fn load_pointer(root: &Path, pointer: &Path, bytes: &[u8]) -> Result<LoadedModels, LoadError> {
    let (current, previous) = pointer_slots(bytes);
    let attempt = current.filter(|name| valid_generation_name(name)).map_or_else(
        || Err(LoadError::Corrupt(pointer.to_path_buf(), "неверный указатель на поколение".into())),
        |name| read_slot(root, name),
    );
    match attempt {
        Ok(models) => Ok(models),
        Err(error) => {
            if let Some(previous) = previous
                && let Ok(mut models) = read_slot(root, previous)
                && models.verified_pair()
            {
                models.recovery = Some(error);
                return Ok(models);
            }
            Err(error)
        }
    }
}

fn pointer_slots(bytes: &[u8]) -> (Option<&str>, Option<&str>) {
    let mut lines = bytes.split(|&byte| byte == b'\n');
    let mut next = || std::str::from_utf8(lines.next()?).ok().map(str::trim).filter(|name| !name.is_empty());
    (next(), next())
}

fn valid_generation_name(name: &str) -> bool {
    name.len() <= 128
        && name.strip_prefix('g').is_some_and(|suffix| {
            suffix.split('-').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        })
}

fn read_slot(root: &Path, name: &str) -> Result<LoadedModels, LoadError> {
    if name == LEGACY_SLOT {
        load_legacy(root)
    } else if valid_generation_name(name) {
        read_verified(&root.join("generations").join(name))
    } else {
        Err(LoadError::Corrupt(root.join(POINTER), "неверный указатель на поколение".into()))
    }
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, LoadError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(LoadError::Io(path.to_path_buf(), error)),
    }
}

fn read_required(path: &Path) -> Result<Vec<u8>, LoadError> {
    read_optional(path)?.ok_or_else(|| LoadError::Corrupt(path.to_path_buf(), "файл из опубликованного поколения отсутствует".into()))
}

fn parse<T: serde::de::DeserializeOwned>(path: &Path, bytes: &[u8]) -> Result<T, LoadError> {
    serde_json::from_slice(bytes).map_err(|error| LoadError::Corrupt(path.to_path_buf(), error.to_string()))
}

fn parse_boss(path: &Path, bytes: &[u8]) -> Result<BossModel, LoadError> {
    let mut model: BossModel = parse(path, bytes)?;
    if model.model_version > MODEL_FORMAT_VERSION
        || model.neural_net.as_mut().is_some_and(|net| !net.upgrade_input_schema())
    {
        return Err(LoadError::Incompatible(path.to_path_buf(), "формат или архитектура Босса"));
    }
    if model.model_version == MODEL_FORMAT_VERSION && model.neural_net.is_none() {
        return Err(LoadError::Corrupt(path.to_path_buf(), "отсутствует нейросеть Босса".into()));
    }
    Ok(model)
}

fn parse_director(path: &Path, bytes: &[u8]) -> Result<DirectorModel, LoadError> {
    let mut model: DirectorModel = parse(path, bytes)?;
    if model.model_version > MODEL_FORMAT_VERSION
        || model.neural_net.as_mut().is_some_and(|net| !net.upgrade_input_schema())
    {
        return Err(LoadError::Incompatible(path.to_path_buf(), "формат или архитектура Директора"));
    }
    if model.model_version == MODEL_FORMAT_VERSION && model.neural_net.is_none() {
        return Err(LoadError::Corrupt(path.to_path_buf(), "отсутствует нейросеть Директора".into()));
    }
    Ok(model)
}

fn load_legacy(root: &Path) -> Result<LoadedModels, LoadError> {
    if let Some(bytes) = read_optional(&root.join(MANIFEST))? {
        return verify_manifest(root, &bytes);
    }
    let boss_path = root.join(BOSS);
    let director_path = root.join(DIRECTOR);
    let boss = read_optional(&boss_path).and_then(|bytes| bytes.map(|bytes| parse_boss(&boss_path, &bytes)).transpose());
    let director = read_optional(&director_path).and_then(|bytes| bytes.map(|bytes| parse_director(&director_path, &bytes)).transpose());
    // Archived releases could ship just one role. Preserve the valid role if the other fails.
    let (boss, director, recovery) = match (boss, director) {
        (Ok(None), Ok(None)) => return Err(LoadError::Absent(root.to_path_buf())),
        (Ok(boss), Ok(director)) => (boss, director, None),
        (Ok(Some(boss)), Err(error)) => (Some(boss), None, Some(error)),
        (Err(error), Ok(Some(director))) => (None, Some(director), Some(error)),
        (Err(error), _) | (_, Err(error)) => return Err(error),
    };
    Ok(LoadedModels { boss, director, manifest: None, recovery })
}

fn read_verified(dir: &Path) -> Result<LoadedModels, LoadError> {
    verify_manifest(dir, &read_required(&dir.join(MANIFEST))?)
}

/// Freeze the currently selected pair in a new, self-contained release directory.
/// A broken current generation must fail the build rather than ship a fallback.
pub(crate) fn stage_release(root: &Path, destination: &Path) -> io::Result<usize> {
    let pointer = root.join(POINTER);
    let source = match read_optional(&pointer).map_err(io::Error::other)? {
        Some(bytes) => {
            let name = pointer_slots(&bytes).0.filter(|name| valid_generation_name(name))
                .ok_or_else(|| io::Error::other(format!("invalid active generation in {}", pointer.display())))?;
            root.join("generations").join(name)
        }
        None => root.to_path_buf(),
    };
    let generation = verify_release(&source)?;
    fs::create_dir(destination)?;
    for name in [BOSS, DIRECTOR, MANIFEST] {
        fs::copy(source.join(name), destination.join(name))?;
    }
    for name in [STATS, REPORT] {
        if let Some(bytes) = read_optional(&source.join(name)).map_err(io::Error::other)? {
            let _: serde_json::Value = serde_json::from_slice(&bytes)?;
            fs::write(destination.join(name), bytes)?;
        }
    }
    let staged = verify_release(destination)?;
    if generation != staged {
        return Err(io::Error::other("model generation changed during packaging"));
    }
    Ok(staged)
}

pub(crate) fn verify_release(root: &Path) -> io::Result<usize> {
    let models = read_verified(root).map_err(io::Error::other)?;
    models.manifest.map(|manifest| manifest.generation_id)
        .ok_or_else(|| io::Error::other("release requires a verified model manifest"))
}

fn verify_manifest(dir: &Path, bytes: &[u8]) -> Result<LoadedModels, LoadError> {
    let manifest_path = dir.join(MANIFEST);
    let manifest: GenerationManifest = parse(&manifest_path, bytes)?;
    if manifest.model_format_version > MODEL_FORMAT_VERSION
        || manifest.sensor_schema_dim != super::sensors::TOTAL_SENSOR_SCHEMA_DIM
        || manifest.sensor_schema_version > super::sensors::SENSOR_SCHEMA_VERSION
    {
        return Err(LoadError::Incompatible(manifest_path, "версия формата моделей или схема наблюдений"));
    }
    let boss_path = dir.join(BOSS);
    let director_path = dir.join(DIRECTOR);
    let boss = read_checked(&boss_path, &manifest.boss_model_hash)?;
    let director = read_checked(&director_path, &manifest.director_model_hash)?;
    for (file, hash) in [(STATS, manifest.training_stats_hash.as_deref()), (REPORT, manifest.report_hash.as_deref())] {
        if let Some(hash) = hash {
            let path = dir.join(file);
            let _: serde_json::Value = parse(&path, &read_checked(&path, hash)?)?;
        }
    }
    Ok(LoadedModels {
        boss: Some(parse_boss(&boss_path, &boss)?),
        director: Some(parse_director(&director_path, &director)?),
        manifest: Some(manifest),
        recovery: None,
    })
}

fn read_checked(path: &Path, hash: &str) -> Result<Vec<u8>, LoadError> {
    let bytes = read_required(path)?;
    if content_hash_hex(&bytes) != hash {
        return Err(LoadError::Corrupt(path.to_path_buf(), "контрольная сумма не совпала".into()));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new() -> Self {
            let sequence = NEXT_PUBLICATION_ID.fetch_add(1, Ordering::Relaxed);
            let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
            let root = std::env::temp_dir().join(format!("anti-vs-checkpoint-{}-{nonce}-{sequence}", std::process::id()));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture(generation: u32) -> (GenerationManifest, Vec<u8>, Vec<u8>) {
        let boss = serde_json::to_vec(&BossModel { generation, ..BossModel::default() }).unwrap();
        let director = serde_json::to_vec(&DirectorModel { generation, ..DirectorModel::default() }).unwrap();
        let manifest = GenerationManifest {
            generation_id: generation as usize,
            model_format_version: MODEL_FORMAT_VERSION,
            fitness_rules_version: super::super::models::FITNESS_RULES_VERSION,
            sensor_schema_dim: super::super::sensors::TOTAL_SENSOR_SCHEMA_DIM,
            sensor_schema_version: super::super::sensors::SENSOR_SCHEMA_VERSION,
            run_seed: 42,
            boss_model_hash: content_hash_hex(&boss),
            director_model_hash: content_hash_hex(&director),
            training_stats_hash: None,
            report_hash: None,
            control_league_digest: None,
            boss_control_fitness: None,
            boss_control_win_rate: None,
            director_control_fitness: None,
            director_control_win_rate: None,
            timestamp: String::new(),
        };
        (manifest, boss, director)
    }

    fn publish_fixture(root: &Path, generation: u32) -> PathBuf {
        let (manifest, boss, director) = fixture(generation);
        publish(root, &manifest, &boss, &director, Some(b"{}"), Some(br#"{"scored":true}"#)).unwrap()
    }

    fn assert_pair(models: &LoadedModels, generation: u32) {
        assert_eq!(models.boss.as_ref().unwrap().generation, generation);
        assert_eq!(models.director.as_ref().unwrap().generation, generation);
        assert_eq!(models.manifest.as_ref().unwrap().generation_id, generation as usize);
    }

    #[test]
    fn legacy_absent_corrupt_and_incompatible_policies_have_distinct_errors() {
        let root = TempRoot::new();
        assert!(matches!(load(&root.0), Err(LoadError::Absent(_))));
        fs::write(root.0.join(BOSS), b"{ malformed").unwrap();
        assert!(matches!(load(&root.0), Err(LoadError::Corrupt(..))));
        let incompatible = BossModel { model_version: MODEL_FORMAT_VERSION + 1, ..BossModel::default() };
        fs::write(root.0.join(BOSS), serde_json::to_vec(&incompatible).unwrap()).unwrap();
        assert!(matches!(load(&root.0), Err(LoadError::Incompatible(..))));
        let missing_net = BossModel { neural_net: None, ..BossModel::default() };
        fs::write(root.0.join(BOSS), serde_json::to_vec(&missing_net).unwrap()).unwrap();
        assert!(matches!(load(&root.0), Err(LoadError::Corrupt(..))));
        let (_, boss, director) = fixture(4);
        fs::write(root.0.join(BOSS), &boss).unwrap();
        let previous = load(&root.0).unwrap();
        assert_eq!(previous.boss.unwrap().generation, 4);
        assert!(previous.director.is_none());
        fs::write(root.0.join(DIRECTOR), b"bad").unwrap();
        let previous = load(&root.0).unwrap();
        assert!(previous.boss.is_some());
        assert!(matches!(previous.recovery, Some(LoadError::Corrupt(..))));
        fs::write(root.0.join(DIRECTOR), &director).unwrap();
        assert!(load(&root.0).unwrap().complete());
    }

    #[test]
    fn staged_generations_do_not_replace_the_active_pair_before_pointer_commit() {
        let root = TempRoot::new();
        publish_fixture(&root.0, 1);
        let pointer = fs::read(root.0.join(POINTER)).unwrap();
        let (manifest, boss, director) = fixture(2);
        let incomplete = root.0.join("generations/g99");
        fs::create_dir(&incomplete).unwrap();
        fs::write(incomplete.join(BOSS), &boss).unwrap();
        assert_pair(&load(&root.0).unwrap(), 1);
        fs::write(incomplete.join(DIRECTOR), &director).unwrap();
        assert_pair(&load(&root.0).unwrap(), 1);
        assert!(publish(&root.0, &manifest, &boss, b"{}", None, None).is_err());
        assert_eq!(fs::read(root.0.join(POINTER)).unwrap(), pointer);
        let staged = stage(&root.0, &manifest, &boss, &director, None, Some(b"{}")).unwrap();
        assert_eq!(fs::read(root.0.join(POINTER)).unwrap(), pointer);
        assert_pair(&load(&root.0).unwrap(), 1);
        activate(&root.0, &staged).unwrap();
        assert_pair(&load(&root.0).unwrap(), 2);
    }

    #[test]
    fn fallback_restores_the_previous_pair_after_visible_generation_damage() {
        let root = TempRoot::new();
        let first = publish_fixture(&root.0, 1);
        // The legacy one-line pointer remains readable when upgrading an installed game.
        fs::write(root.0.join(POINTER), first.file_name().unwrap().to_str().unwrap()).unwrap();
        assert_pair(&load(&root.0).unwrap(), 1);
        let second = publish_fixture(&root.0, 2);
        fs::write(second.join(REPORT), b"{}").unwrap();
        let rolled_back = load(&root.0).unwrap();
        assert_pair(&rolled_back, 1);
        assert!(matches!(rolled_back.recovery, Some(LoadError::Corrupt(..))));

        let replacement = publish_fixture(&root.0, 3);
        let bytes = fs::read(root.0.join(POINTER)).unwrap();
        assert_eq!(pointer_slots(&bytes), (replacement.file_name().and_then(|name| name.to_str()), first.file_name().and_then(|name| name.to_str())));
        let mut damaged_pointer = vec![0xff, b'\n'];
        damaged_pointer.extend(first.file_name().unwrap().to_str().unwrap().as_bytes());
        fs::write(root.0.join(POINTER), damaged_pointer).unwrap();
        assert_pair(&load(&root.0).unwrap(), 1);
        fs::write(root.0.join(POINTER), b"completely invalid").unwrap();
        let recovered = load(&root.0).unwrap();
        assert_pair(&recovered, 1);
        assert!(matches!(recovered.recovery, Some(LoadError::Corrupt(..))));
        fs::remove_file(root.0.join(POINTER)).unwrap();
        let recovered = load(&root.0).unwrap();
        assert_pair(&recovered, 1);
        assert!(matches!(recovered.recovery, Some(LoadError::Absent(..))));
        fs::write(root.0.join(POINTER), b"invalid again").unwrap();
        fs::write(root.0.join(BACKUP_POINTER), b"invalid backup").unwrap();
        assert!(matches!(load(&root.0), Err(LoadError::Corrupt(..))));
    }

    #[test]
    fn first_published_checkpoint_can_recover_the_packaged_legacy_pair() {
        let root = TempRoot::new();
        let (manifest, boss, director) = fixture(7);
        fs::write(root.0.join(MANIFEST), serde_json::to_vec(&manifest).unwrap()).unwrap();
        fs::write(root.0.join(BOSS), &boss).unwrap();
        fs::write(root.0.join(DIRECTOR), &director).unwrap();
        let active = publish_fixture(&root.0, 8);
        assert_pair(&load(&root.0).unwrap(), 8);
        fs::remove_file(active.join(DIRECTOR)).unwrap();
        assert_pair(&load(&root.0).unwrap(), 7);
    }

    #[test]
    fn release_freezes_only_the_active_verified_generation() {
        let root = TempRoot::new();
        publish_fixture(&root.0, 7);
        let active = publish_fixture(&root.0, 8);
        let out = root.0.join("release");
        assert_eq!(stage_release(&root.0, &out).unwrap(), 8);
        assert_pair(&load(&out).unwrap(), 8);
        assert_eq!(fs::read_dir(&out).unwrap().count(), 5);
        assert!(stage_release(&root.0, &out).is_err());

        fs::write(active.join(DIRECTOR), b"bad").unwrap();
        assert_pair(&load(&root.0).unwrap(), 7);
        let invalid = root.0.join("invalid");
        assert!(stage_release(&root.0, &invalid).is_err());
        assert!(!invalid.exists());
    }

    #[test]
    fn concurrent_readers_see_complete_pairs_during_pointer_replacement() {
        let root = TempRoot::new();
        publish_fixture(&root.0, 1);
        let gate = std::sync::Barrier::new(3);
        std::thread::scope(|scope| {
            let reader = scope.spawn(|| {
                gate.wait();
                for _ in 0..32 {
                    let models = load(&root.0).unwrap();
                    let generation = models.boss.as_ref().unwrap().generation;
                    assert_pair(&models, generation);
                    assert!(models.recovery.is_none());
                }
            });
            let writer = scope.spawn(|| {
                gate.wait();
                for generation in 2..=4 {
                    publish_fixture(&root.0, generation);
                }
            });
            gate.wait();
            for generation in 5..=7 {
                publish_fixture(&root.0, generation);
            }
            reader.join().unwrap();
            writer.join().unwrap();
        });
        let bytes = fs::read(root.0.join(POINTER)).unwrap();
        let (current, previous) = pointer_slots(&bytes);
        let current = read_slot(&root.0, current.unwrap()).unwrap();
        let previous = read_slot(&root.0, previous.unwrap()).unwrap();
        assert_ne!(current.manifest.unwrap().generation_id, previous.manifest.unwrap().generation_id);
    }
}
