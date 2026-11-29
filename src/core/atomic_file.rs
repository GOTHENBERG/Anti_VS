use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_STAGE: AtomicU64 = AtomicU64::new(0);

struct StagedFile(PathBuf);

impl Drop for StagedFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Flush a new file, then publish it at the destination in one same-volume rename.
/// Readers see the old file or the complete replacement. The caller owns directory
/// creation and uses an exclusive lock for transactions spanning multiple files.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if path.file_name().is_none() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "file name required"));
    }
    let parent = path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let (mut file, staged) = loop {
        let counter = NEXT_STAGE.fetch_add(1, Ordering::Relaxed);
        let temporary = parent.join(format!(".anti-vs-{}-{counter}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&temporary) {
            Ok(file) => break (file, StagedFile(temporary)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let prepared = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    prepared?;
    fs::rename(&staged.0, path)?;
    sync_directory(parent)
}

/// Keep the returned file open for the transaction. The OS releases the lock
/// when the file closes, including after process termination.
pub(crate) fn exclusive_lock(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
    file.lock()?;
    Ok(file)
}

pub(crate) fn sync_directory(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    return File::open(path)?.sync_all();
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("anti-vs-atomic-{}-{}", std::process::id(), fastrand::u64(..)));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn atomic_replacement_readers_see_a_complete_file() {
        let directory = TestDir::new();
        let destination = directory.0.join("current");
        let old = vec![1; 64 * 1024];
        let new = vec![2; old.len()];
        write(&destination, &old).unwrap();
        let barrier = Barrier::new(2);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                barrier.wait();
                for turn in 0..16 {
                    write(&destination, if turn % 2 == 0 { &new } else { &old }).unwrap();
                }
            });
            barrier.wait();
            for _ in 0..200 {
                let bytes = fs::read(&destination).unwrap();
                assert!(bytes == old || bytes == new);
            }
        });
        assert_eq!(fs::read(&destination).unwrap(), old);
    }

    #[test]
    fn failed_rename_cleans_stage_and_preserves_destination() {
        let directory = TestDir::new();
        let destination = directory.0.join("published");
        fs::create_dir(&destination).unwrap();
        fs::write(destination.join("marker"), b"old").unwrap();
        assert!(write(&destination, b"new").is_err());
        assert_eq!(fs::read(destination.join("marker")).unwrap(), b"old");
        assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 1);
    }
}
