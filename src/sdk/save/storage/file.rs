//! Crash-safe file writes and verified reads (blocking: run them on `IoTaskPool`).
//!
//! [`write_atomic`] commits `bytes` to `path` so that a crash or a failure at any step leaves the slot loadable
//! and the older versions in place:
//! 1. refuse `bytes` over the size limit (a file that could never be read back is never written);
//! 2. write `<file>.tmp` in the same folder (same volume: the rename below stays a rename), flush, `sync_all`,
//!    and read it back to compare;
//! 3. stage the current `<file>`: if it passes the caller's validity check (a game save: a valid envelope with
//!    a decodable payload of a supported version; the settings file: parsable settings) it is copied to
//!    `<file>.bak.tmp` and that copy is synced (`sync_all`) before anything is renamed; if it is damaged or from a newer build it is copied aside as `<file>.corrupt-<n>` (kept for
//!    support, never made a backup, so it cannot push a good backup out); if it cannot be read at all (locked,
//!    no permission) the write stops here and nothing changes;
//! 4. `std::fs::rename(<file>.tmp, <file>)`, which replaces the target in one step. On Windows (Rust 1.97) that is
//!    `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` (falling back to `FileRenameInfoEx` with POSIX semantics), a
//!    same-volume metadata operation; on Unix `rename(2)`, atomic by POSIX. The folder is then synced (below).
//!    If the rename fails (e.g. the file is held open by another program) the staged copy is dropped and the
//!    backups are untouched;
//! 5. only then rotate the backups: `<file>.bak<k>` -> `<file>.bak<k+1>` and the staged copy becomes
//!    `<file>.bak1`. Only the run of valid backups in front of the first gap moves: a missing backup is a gap, a
//!    damaged one (or one from a newer build) is set aside as `<file>.corrupt-<n>` and becomes the gap, so a
//!    damaged backup never moves over a good older one. Without a gap the oldest falls off.
//!
//! After the rotation the folder is synced again.
//!
//! Durability (what survives a power loss), honestly: file contents are flushed with `File::sync_all`
//! (`fsync` / `FlushFileBuffers`) before they are renamed into place, so a renamed file is never empty or
//! half-written. Renames are made durable with [`sync_folder`]: on Unix `fsync` of the folder; on Windows
//! `FlushFileBuffers` on a folder handle (opened with `FILE_FLAG_BACKUP_SEMANTICS` and write access; NTFS also
//! journals renames on its own). Both are best effort: a platform or file system that refuses only logs at debug
//! level, the data is still written. A crash between two renames of the rotation can cost one backup, never the
//! committed main file.
//!
//! Leftover `.tmp` / `.bak.tmp` files from a crash are never read and are overwritten by the next write.
//! [`read_first_valid`] reads the file (size-limited), checks the envelope and the caller's decoding and, when the
//! file is missing or damaged, falls back to the newest valid backup (reported, so the caller can tell the
//! player). A file from a newer build is reported as such and never replaced by an older backup.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use super::envelope::{EnvelopeInfo, open};
use super::error::StorageError;

/// `<path><suffix>`, e.g. `slot_0.sav.tmp`.
pub fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// The `k`-th backup of `path` (1 = newest).
pub fn backup_path(path: &Path, k: u32) -> PathBuf {
    sibling(path, &format!(".bak{k}"))
}

/// Reads `path` whole if it is at most `max_bytes`.
fn read_limited(path: &Path, max_bytes: u64) -> Result<Vec<u8>, StorageError> {
    let size = fs::metadata(path)?.len();
    if size > max_bytes {
        return Err(StorageError::Corrupt { reason: format!("{size} bytes, more than the {max_bytes} allowed") });
    }
    Ok(fs::read(path)?)
}

/// Reads and verifies one file (no backup fallback).
pub fn read_one(path: &Path, kind: &str, max_bytes: u64) -> Result<(EnvelopeInfo, Vec<u8>), StorageError> {
    let bytes = read_limited(path, max_bytes)?;
    let (info, payload) = open(&bytes, kind)?;
    Ok((info, payload.to_vec()))
}

/// Reads `path` and decodes it with `decode`; when the file is missing or damaged (envelope or payload), the
/// newest backup `1..=backups` that decodes is used instead (`Some(k)`). A newer-version or unreadable main file
/// is reported as it is: falling back would silently load older progress.
pub fn read_first_valid<T>(
    path: &Path,
    kind: &str,
    max_bytes: u64,
    backups: u32,
    decode: impl Fn(&EnvelopeInfo, &[u8]) -> Result<T, StorageError>,
) -> Result<(T, Option<u32>), StorageError> {
    let attempt =
        |candidate: &Path| read_one(candidate, kind, max_bytes).and_then(|(info, payload)| decode(&info, &payload));
    let main = match attempt(path) {
        Ok(value) => return Ok((value, None)),
        Err(error @ (StorageError::UnsupportedVersion { .. } | StorageError::Io { .. } | StorageError::NoStorage)) => {
            return Err(error);
        }
        Err(error) => error,
    };
    for k in 1..=backups {
        if let Ok(value) = attempt(&backup_path(path, k)) {
            return Ok((value, Some(k)));
        }
    }
    Err(main)
}

/// The first free `<file>.corrupt-<n>` name.
fn corrupt_name(path: &Path) -> PathBuf {
    let mut n = 1u32;
    loop {
        let candidate = sibling(path, &format!(".corrupt-{n}"));
        if !candidate.exists() || n == u32::MAX {
            return candidate;
        }
        n += 1;
    }
}

/// Keeps a damaged file aside as `<file>.corrupt-<n>` (moved); returns the new name.
pub fn set_aside(path: &Path) -> Result<PathBuf, StorageError> {
    let target = corrupt_name(path);
    fs::rename(path, &target)?;
    Ok(target)
}

/// Whether `bytes` are a valid file of the caller's kind (decides if the current file may become a backup).
pub type ValidFile = fn(&[u8]) -> bool;

/// What step 3 of the module doc found.
enum Staged {
    /// No current file.
    Nothing,
    /// A copy of the valid current file, to become `.bak1` after the commit.
    Backup(PathBuf),
    /// The current file was damaged or newer; a copy is kept aside.
    SetAside,
}

/// Step 3 of the module doc.
fn stage_current(path: &Path, check: ValidFile, max_bytes: u64, backups: u32) -> Result<Staged, StorageError> {
    let bytes = match read_limited(path, max_bytes) {
        Ok(bytes) => bytes,
        Err(StorageError::NotFound) => return Ok(Staged::Nothing),
        // Too large to read counts as damaged; anything else (locked, no permission) stops the write.
        Err(StorageError::Corrupt { .. }) => Vec::new(),
        Err(error) => return Err(error),
    };
    if !bytes.is_empty() && check(&bytes) {
        if backups == 0 {
            return Ok(Staged::Nothing);
        }
        let staged = sibling(path, ".bak.tmp");
        fs::copy(path, &staged)?;
        // A read-only current file (the player or a sync tool set it) copies its flag: on Windows that would make
        // the staged copy impossible to sync, and the backup it becomes impossible to replace later.
        writable(&staged)?;
        // The copy must be on disk before the rotation renames it over an older backup.
        if let Err(error) = sync_file(&staged) {
            let _ = fs::remove_file(&staged);
            return Err(error);
        }
        return Ok(Staged::Backup(staged));
    }
    let aside = corrupt_name(path);
    fs::copy(path, &aside)?;
    bevy::log::warn!(
        "{} was damaged or written by a newer build; a copy is kept as {}",
        path.display(),
        aside.display()
    );
    Ok(Staged::SetAside)
}

/// The first backup index (1-based, at most `backups`) that is free for the rotation: missing, or damaged (then
/// set aside first). `backups` when every backup is valid (the oldest falls off).
fn first_gap(path: &Path, check: ValidFile, max_bytes: u64, backups: u32) -> Result<u32, StorageError> {
    for k in 1..=backups {
        let backup = backup_path(path, k);
        match read_limited(&backup, max_bytes) {
            Err(StorageError::NotFound) => return Ok(k),
            Ok(bytes) if check(&bytes) => {}
            Ok(_) | Err(StorageError::Corrupt { .. }) => {
                let aside = set_aside(&backup)?;
                bevy::log::warn!("{} was damaged; kept as {}", backup.display(), aside.display());
                return Ok(k);
            }
            Err(error) => return Err(error),
        }
    }
    Ok(backups)
}

/// Step 5 of the module doc.
fn rotate_backups(
    path: &Path,
    staged: &Path,
    check: ValidFile,
    max_bytes: u64,
    backups: u32,
) -> Result<(), StorageError> {
    let gap = first_gap(path, check, max_bytes, backups)?;
    for k in (1..gap).rev() {
        fs::rename(backup_path(path, k), backup_path(path, k + 1))?;
        crash_point(Step::Rotated(k));
    }
    fs::rename(staged, backup_path(path, 1))?;
    Ok(())
}

/// The points of [`write_atomic`] a test can stop it at (see `crash_point`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    /// `.tmp` written and synced.
    TmpWritten,
    /// The current file staged (`.bak.tmp` or `.corrupt-<n>`).
    Staged,
    /// `.tmp` renamed over the file.
    Committed,
    /// `.bak<k>` moved to `.bak<k+1>`.
    Rotated(u32),
    /// The staged copy became `.bak1`.
    Done,
}

#[cfg(test)]
thread_local! {
    /// The step at which [`write_atomic`] stops dead on this thread (tests: a crash or power cut there).
    pub(super) static CRASH_AT: std::cell::Cell<Option<Step>> = const { std::cell::Cell::new(None) };
}

/// Tests: unwinds out of the writer at the chosen step, leaving the files exactly as a crash would.
#[cfg(test)]
fn crash_point(step: Step) {
    assert!(CRASH_AT.with(std::cell::Cell::get) != Some(step), "simulated crash at {step:?}");
}

#[cfg(not(test))]
fn crash_point(_step: Step) {}

/// Writes `bytes` to `path` crash-safely, keeping `backups` older versions (see the module doc). `check` and
/// `max_bytes` decide whether the current file is good enough to become a backup; `max_bytes` also caps `bytes`.
pub fn write_atomic(
    path: &Path,
    bytes: &[u8],
    check: ValidFile,
    max_bytes: u64,
    backups: u32,
) -> Result<(), StorageError> {
    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    if size > max_bytes {
        return Err(StorageError::Corrupt {
            reason: format!("{size} bytes to write, more than the {max_bytes} allowed"),
        });
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let tmp = sibling(path, ".tmp");
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()?;
    }
    if fs::read(&tmp)? != bytes {
        return Err(StorageError::Corrupt { reason: "the written file reads back differently".to_owned() });
    }
    crash_point(Step::TmpWritten);
    let staged = stage_current(path, check, max_bytes, backups)?;
    crash_point(Step::Staged);
    if let Err(error) = fs::rename(&tmp, path) {
        if let Staged::Backup(copy) = &staged {
            let _ = fs::remove_file(copy);
        }
        return Err(error.into());
    }
    sync_folder(path);
    crash_point(Step::Committed);
    if let Staged::Backup(copy) = staged {
        // The new file is committed; a failed rotation only costs a backup, so it is logged, not returned.
        if let Err(error) = rotate_backups(path, &copy, check, max_bytes, backups) {
            bevy::log::warn!("{}: backups not rotated: {error}", path.display());
        }
        sync_folder(path);
    }
    crash_point(Step::Done);
    Ok(())
}

/// Clears a copied read-only flag (Windows only: on Unix the folder decides about renames, and clearing the flag
/// there would make the file writable for everyone).
#[cfg_attr(not(windows), expect(clippy::unnecessary_wraps, reason = "fallible on Windows only; one signature"))]
fn writable(path: &Path) -> Result<(), StorageError> {
    #[cfg(windows)]
    {
        let mut permissions = fs::metadata(path)?.permissions();
        if permissions.readonly() {
            #[expect(clippy::permissions_set_readonly_false, reason = "Windows: only clears the read-only attribute")]
            permissions.set_readonly(false);
            fs::set_permissions(path, permissions)?;
        }
    }
    #[cfg(not(windows))]
    let _ = path;
    Ok(())
}

/// Flushes a file's contents to the disk (write access is needed for `FlushFileBuffers` on Windows).
pub fn sync_file(path: &Path) -> Result<(), StorageError> {
    fs::OpenOptions::new().write(true).open(path)?.sync_all()?;
    Ok(())
}

/// Flushes the folder holding `path`, so renames inside it survive a power loss (see the module doc).
pub fn sync_folder_of(path: &Path) -> Result<(), StorageError> {
    let Some(folder) = path.parent().filter(|folder| !folder.as_os_str().is_empty()) else {
        return Ok(());
    };
    #[cfg(unix)]
    fs::File::open(folder)?.sync_all()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        /// `FILE_FLAG_BACKUP_SEMANTICS`: needed to open a folder handle.
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(folder)?
            .sync_all()?;
    }
    #[cfg(not(any(unix, windows)))]
    let _ = folder;
    Ok(())
}

/// [`sync_folder_of`], best effort (a refusal is logged at debug level only).
fn sync_folder(path: &Path) {
    if let Err(error) = sync_folder_of(path) {
        bevy::log::debug!("{}: folder not synced: {error}", path.display());
    }
}
