use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use super::PlayerSettings;
use crate::core::atomic_file;

pub(super) const PATH: &str = "player_settings.json";
const VERSION: u64 = 1;

#[derive(Serialize)]
struct Document<'a> {
    version: u64,
    settings: &'a PlayerSettings,
}

struct Loaded {
    settings: PlayerSettings,
    bytes: Vec<u8>,
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn path_error(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

fn invalid_data(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

fn decode(bytes: &[u8]) -> io::Result<PlayerSettings> {
    let mut doc: Value = serde_json::from_slice(bytes).map_err(invalid_data)?;
    let fields = doc.as_object_mut().ok_or_else(|| invalid_data("expected a settings object"))?;
    let payload = match fields.remove("version") {
        Some(version) => {
            let version = version.as_u64().ok_or_else(|| invalid_data("invalid settings version"))?;
            if version != VERSION {
                return Err(io::Error::new(io::ErrorKind::Unsupported, format!("settings version {version}")));
            }
            fields.remove("settings")
                .filter(Value::is_object)
                .ok_or_else(|| invalid_data("missing settings object"))?
        }
        None if fields.contains_key("settings") => return Err(invalid_data("missing settings version")),
        None => doc,
    };
    let mut settings: PlayerSettings = serde_json::from_value(payload).map_err(invalid_data)?;
    settings.nickname = settings.nickname.chars().take(32).collect();
    settings.skin %= 5;
    settings.volumes.normalized();
    Ok(settings)
}

fn read(path: &Path) -> io::Result<Loaded> {
    let bytes = fs::read(path).map_err(|error| path_error(path, error))?;
    let settings = decode(&bytes).map_err(|error| path_error(path, error))?;
    Ok(Loaded { settings, bytes })
}

pub(super) fn load(path: &Path) -> (PlayerSettings, Option<String>) {
    let primary_error = match read(path) {
        Ok(loaded) => return (loaded.settings, None),
        Err(error) => error,
    };
    let backup = read(&sidecar(path, ".bak"));
    if primary_error.kind() == io::ErrorKind::NotFound
        && backup.as_ref().is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
    {
        return (PlayerSettings::default(), None);
    }

    eprintln!("Не удалось прочитать настройки. {primary_error}");
    let reason = match primary_error.kind() {
        io::ErrorKind::InvalidData => "Файл настроек повреждён.",
        io::ErrorKind::Unsupported => "Файл настроек имеет другую версию.",
        io::ErrorKind::NotFound => "Основной файл настроек отсутствует.",
        io::ErrorKind::PermissionDenied => "Нет доступа к файлу настроек.",
        _ => "Не удалось прочитать файл настроек.",
    };
    match backup {
        Ok(loaded) => (loaded.settings, Some(format!("{reason} Загружена резервная копия."))),
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                eprintln!("Не удалось прочитать резервную копию настроек. {error}");
            }
            (PlayerSettings::default(), Some(format!("{reason} Загружены настройки по умолчанию.")))
        }
    }
}

pub(super) fn save(path: &Path, settings: &PlayerSettings) -> io::Result<()> {
    save_using(path, settings, atomic_file::write)
}

fn save_using(
    path: &Path,
    settings: &PlayerSettings,
    mut replace: impl FnMut(&Path, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(&Document { version: VERSION, settings }).map_err(invalid_data)?;
    let lock_path = sidecar(path, ".lock");
    let _lock = atomic_file::exclusive_lock(&lock_path).map_err(|error| path_error(&lock_path, error))?;
    let backup_path = sidecar(path, ".bak");
    let primary = match read(path) {
        Ok(loaded) => Some(loaded),
        Err(error) if can_recover(&error) => None,
        Err(error) => return Err(error),
    };
    let backup_exists = match read(&backup_path) {
        Ok(_) => true,
        Err(error) if can_recover(&error) => false,
        Err(error) => return Err(error),
    };

    // The older valid data is published first. Until the primary replacement,
    // a reader sees either the old settings or a known-good recovery copy.
    if let Some(primary) = primary {
        if primary.bytes == bytes && backup_exists {
            return Ok(());
        }
        replace(&backup_path, &primary.bytes).map_err(|error| path_error(&backup_path, error))?;
    } else if !backup_exists {
        replace(&backup_path, &bytes).map_err(|error| path_error(&backup_path, error))?;
    }
    replace(path, &bytes).map_err(|error| path_error(path, error))
}

fn can_recover(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::InvalidData)
}

pub(super) fn save_warning(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::Unsupported => "Настройки не сохранены. Для файла нужна другая версия игры.",
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem =>
            "Настройки не сохранены. Проверьте права записи в папке игры.",
        _ => "Настройки не сохранены. Проверьте папку игры и свободное место.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new(name: &str) -> Self {
            let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
            let path = std::env::temp_dir().join(format!("anti-vs-settings-{name}-{}-{nonce}", std::process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn settings(&self) -> PathBuf {
            self.0.join(PATH)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn profile(nickname: &str) -> PlayerSettings {
        PlayerSettings { nickname: nickname.to_owned(), ..PlayerSettings::default() }
    }

    #[test]
    fn reads_unversioned_settings_and_migrates_on_save() {
        let directory = TestDirectory::new("legacy");
        let path = directory.settings();
        let (default, notice) = load(&path);
        assert_eq!(default.nickname, PlayerSettings::default().nickname);
        assert!(notice.is_none());
        let legacy = br#"{"nickname":"Legacy","skin":8,"move_left":"Left"}"#;
        fs::write(&path, legacy).unwrap();

        let (settings, notice) = load(&path);
        assert_eq!(settings.nickname, "Legacy");
        assert_eq!(settings.skin, 3);
        assert_eq!(settings.move_left, "Left");
        assert_eq!(settings.move_right, "D");
        assert!(notice.is_none());
        save(&path, &settings).unwrap();

        let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["version"], VERSION);
        assert_eq!(saved["settings"]["nickname"], "Legacy");
        assert_eq!(fs::read(sidecar(&path, ".bak")).unwrap(), legacy);
    }

    #[test]
    fn mob_art_defaults_to_latest_and_remembers_an_explicit_selection() {
        let directory = TestDirectory::new("mob-pack");
        let path = directory.settings();
        assert_eq!(load(&path).0.mob_pack, 0);
        assert_eq!(decode(br#"{"nickname":"Old profile"}"#).unwrap().mob_pack, 0);
        let mut settings = profile("Art");
        for id in [4, 7, 4, 0] {
            settings.mob_pack = id;
            save(&path, &settings).unwrap();
            let (readback, notice) = load(&path);
            assert!(notice.is_none());
            assert_eq!(readback.mob_pack, id);
            assert_eq!(readback.nickname, "Art");
        }
    }

    #[test]
    fn corrupt_primary_recovers_previous_valid_profile_and_preserves_backup_on_save() {
        let directory = TestDirectory::new("corrupt");
        let path = directory.settings();
        save(&path, &profile("Previous")).unwrap();
        save(&path, &profile("Current")).unwrap();
        let backup_path = sidecar(&path, ".bak");
        let previous = fs::read(&backup_path).unwrap();
        fs::write(&path, b"{").unwrap();

        let (settings, notice) = load(&path);
        assert_eq!(settings.nickname, "Previous");
        assert!(notice.unwrap().contains("повреждён"));
        save(&path, &profile("Recovered")).unwrap();
        assert_eq!(fs::read(&backup_path).unwrap(), previous);
        assert_eq!(load(&path).0.nickname, "Recovered");
        assert!(load(&path).1.is_none());

        fs::write(&path, br#"{"version":1}"#).unwrap();
        fs::write(&backup_path, b"invalid json").unwrap();
        let (settings, notice) = load(&path);
        assert_eq!(settings.nickname, PlayerSettings::default().nickname);
        assert!(notice.unwrap().contains("повреждён"));
    }

    #[test]
    fn interrupted_save_and_denied_replacement_keep_a_readable_profile() {
        let directory = TestDirectory::new("interrupt");
        let path = directory.settings();
        save(&path, &profile("First")).unwrap();
        save(&path, &profile("Current")).unwrap();

        let error = save_using(&path, &profile("Next"), |destination, contents| {
            if destination == path {
                // Emulate interruption after staging incomplete bytes beside the destination.
                fs::write(sidecar(&path, ".unfinished"), &contents[..5])?;
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            atomic_file::write(destination, contents)
        }).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert!(save_warning(&error).contains("права записи"));
        assert_eq!(load(&path).0.nickname, "Current");
        assert_eq!(read(&sidecar(&path, ".bak")).unwrap().settings.nickname, "Current");

        fs::remove_file(&path).unwrap();
        let (settings, notice) = load(&path);
        assert_eq!(settings.nickname, "Current");
        assert!(notice.unwrap().contains("резервная копия"));
    }

    #[test]
    fn unsupported_primary_or_backup_is_not_overwritten() {
        let directory = TestDirectory::new("future");
        let path = directory.settings();
        let backup = sidecar(&path, ".bak");
        let future = br#"{"version":99,"settings":{"nickname":"Future"}}"#;
        fs::write(&path, future).unwrap();
        assert!(load(&path).1.unwrap().contains("версию"));
        assert_eq!(save(&path, &profile("Local")).unwrap_err().kind(), io::ErrorKind::Unsupported);
        assert_eq!(fs::read(&path).unwrap(), future);

        fs::remove_file(&path).unwrap();
        save(&path, &profile("Current")).unwrap();
        fs::write(&backup, future).unwrap();
        assert_eq!(save(&path, &profile("Local")).unwrap_err().kind(), io::ErrorKind::Unsupported);
        assert_eq!(fs::read(&backup).unwrap(), future);
        assert_eq!(load(&path).0.nickname, "Current");
    }

    #[test]
    fn filesystem_refusal_preserves_settings() {
        let directory = TestDirectory::new("refusal");
        let path = directory.settings();
        let backup = sidecar(&path, ".bak");
        save(&path, &profile("Current")).unwrap();
        let contents = fs::read(&path).unwrap();
        fs::remove_file(&backup).unwrap();
        fs::create_dir(&backup).unwrap();
        assert!(save(&path, &profile("Next")).is_err());
        assert_eq!(fs::read(&path).unwrap(), contents);
    }
}
