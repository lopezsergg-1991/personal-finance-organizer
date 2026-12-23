//! Local-only, no-overwrite backups. Paths are native inputs, never webview inputs.

use crate::StoreError;
use rusqlite::{
    Connection, OpenFlags,
    backup::{Backup, StepResult},
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;
use uuid::Uuid;

fn private_directory(path: &Path) -> Result<(), StoreError> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    match builder.create(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
            if fs::symlink_metadata(path)?.file_type().is_dir() {
                Ok(())
            } else {
                Err(StoreError::Backup(
                    "Backup location is not a regular directory.",
                ))
            }
        }
        Err(err) => Err(err.into()),
    }
}

fn verify_exact_file(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_file() {
        return Err(StoreError::Backup("Existing backup is not a regular file."));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(StoreError::Backup(
                "Existing backup permissions are not private.",
            ));
        }
    }
    if fs::read(path)? != bytes {
        return Err(StoreError::Backup(
            "Existing source backup does not match; it was not overwritten.",
        ));
    }
    Ok(())
}

/// Persist exact bytes using a private temporary file and no-clobber publication.
/// A successful retry verifies the existing file instead of replacing it.
pub(crate) fn legacy_source_backup(
    dir: &Path,
    digest: &str,
    bytes: &[u8],
) -> Result<String, StoreError> {
    private_directory(dir)?;
    let filename = format!("legacy-household-{digest}.json");
    let path = dir.join(&filename);
    match fs::symlink_metadata(&path) {
        Ok(_) => {
            verify_exact_file(&path, bytes)?;
            return Ok(filename);
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err.into()),
    }
    let mut file = NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    match file.persist_noclobber(&path) {
        Ok(_) => verify_exact_file(&path, bytes)?,
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => {
            verify_exact_file(&path, bytes)?;
        }
        Err(error) => return Err(error.error.into()),
    }
    Ok(filename)
}

/// Snapshot the previous SQLite schema while the caller holds a reserved write
/// lock on the original connection. The separate read-only source connection
/// sees all committed data, including WAL pages, with writes blocked.
pub(crate) fn schema_v1_backup(
    source: &Path,
    expected_application: i64,
) -> Result<PathBuf, StoreError> {
    let parent = source
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let dir = parent.join("backups");
    private_directory(&dir)?;
    let temp = NamedTempFile::new_in(&dir)?;
    {
        let read = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        read.busy_timeout(Duration::from_secs(5))?;
        let mut target = Connection::open(temp.path())?;
        {
            let backup = Backup::new(&read, &mut target)?;
            let deadline = Instant::now() + Duration::from_secs(15);
            loop {
                match backup.step(128)? {
                    StepResult::Done => break,
                    StepResult::More => {}
                    StepResult::Busy | StepResult::Locked if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(20));
                    }
                    _ => {
                        return Err(StoreError::Backup(
                            "Database backup could not acquire a lock.",
                        ));
                    }
                }
            }
        }
        let integrity: String = target.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        let version: i64 = target.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let application: i64 =
            target.pragma_query_value(None, "application_id", |row| row.get(0))?;
        if integrity != "ok" || version != 1 || application != expected_application {
            return Err(StoreError::Backup(
                "The SQLite upgrade backup failed validation.",
            ));
        }
    }
    temp.as_file().sync_all()?;
    let path = dir.join(format!("schema-v1-{}.sqlite", Uuid::new_v4()));
    temp.persist_noclobber(&path).map_err(|err| err.error)?;
    Ok(path)
}
