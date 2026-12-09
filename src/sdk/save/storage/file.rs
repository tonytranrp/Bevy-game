//! Crash-safe file writes and verified reads (blocking: run them on `IoTaskPool`).
//!
//! [`write_atomic`] commits `bytes` to `path` so that a crash at any moment leaves a loadable file:
//! 1. write `<file>.tmp` in the same folder (same volume: the rename below stays a rename), flush, `sync_all`,
//!    and read it back to compare;
//! 2. rotate backups: `<file>.bak<k>` -> `<file>.bak<k+1>` (the oldest falls off), then the current `<file>` is
//!    copied to `<file>.bak1`, but only if it passes the caller's validity check (a game save: a valid envelope;
//!    the settings file: parsable settings). A damaged current file is never made a backup
//!    (it would push out a good one): it is kept aside as `<file>.corrupt-<n>` for support;
//! 3. `std::fs::rename(<file>.tmp, <file>)`, which replaces the target in one step. On Windows (Rust 1.97) that is
//!    `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` (falling back to `FileRenameInfoEx` with POSIX semantics), a
//!    same-volume metadata operation; on Unix `rename(2)`, atomic by POSIX, after which the folder is synced.
//!
//! A leftover `.tmp` from a crash is never read and is overwritten by the next save. [`read_verified`] reads the
//! file (size-limited), checks the envelope and, when the file is missing or damaged, falls back to the newest
//! valid backup (reported, so the caller can tell the player). A file from a newer build is reported as such and
//! never replaced by an older backup.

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

/// A file read and verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedFile {
    pub info: EnvelopeInfo,
    pub payload: Vec<u8>,
    /// `Some(k)` when the main file was missing or damaged and backup `k` was used.
    pub from_backup: Option<u32>,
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

/// Reads `path`, falling back to its backups `1..=backups` when it is missing or damaged (see the module doc).
pub fn read_verified(path: &Path, kind: &str, max_bytes: u64, backups: u32) -> Result<VerifiedFile, StorageError> {
    let main = match read_one(path, kind, max_bytes) {
        Ok((info, payload)) => return Ok(VerifiedFile { info, payload, from_backup: None }),
        Err(error @ (StorageError::UnsupportedVersion { .. } | StorageError::Io { .. } | StorageError::NoStorage)) => return Err(error),
        Err(error) => error,
    };
    for k in 1..=backups {
        if let Ok((info, payload)) = read_one(&backup_path(path, k), kind, max_bytes) {
            return Ok(VerifiedFile { info, payload, from_backup: Some(k) });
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

/// Keeps a damaged file aside as `<file>.corrupt-<n>`; returns the new name.
pub fn set_aside(path: &Path) -> Result<PathBuf, StorageError> {
    let target = corrupt_name(path);
    fs::rename(path, &target)?;
    Ok(target)
}

/// Whether `bytes` are a valid file of the caller's kind (decides if the current file may become a backup).
pub type ValidFile = fn(&[u8]) -> bool;

/// Whether the file at `path` is valid by `check` (and within `max_bytes`).
fn current_is_valid(path: &Path, check: ValidFile, max_bytes: u64) -> bool {
    read_limited(path, max_bytes).is_ok_and(|bytes| check(&bytes))
}

/// A [`ValidFile`] check for envelope files of `kind`, e.g. `|bytes| is_envelope_of(bytes, "game")`.
pub fn is_envelope_of(bytes: &[u8], kind: &str) -> bool {
    open(bytes, kind).is_ok()
}

/// Step 2 of the module doc: rotate the backups and back up the current file (or set it aside if damaged).
fn rotate_backups(path: &Path, check: ValidFile, max_bytes: u64, backups: u32) -> Result<(), StorageError> {
    if !path.exists() {
        return Ok(());
    }
    match current_is_valid(path, check, max_bytes) {
        true if backups > 0 => {
            for k in (1..backups).rev() {
                let from = backup_path(path, k);
                if from.exists() {
                    fs::rename(&from, backup_path(path, k + 1))?;
                }
            }
            let staged = sibling(path, ".bak.tmp");
            fs::copy(path, &staged)?;
            fs::rename(&staged, backup_path(path, 1))?;
        }
        true => {}
        // A newer build's file is kept aside too: a downgrade must not silently destroy newer progress.
        false => {
            let aside = set_aside(path)?;
            bevy::log::warn!("{} was damaged or newer; kept as {}", path.display(), aside.display());
        }
    }
    Ok(())
}

/// Writes `bytes` to `path` crash-safely, keeping `backups` older versions (see the module doc). `check` and
/// `max_bytes` decide whether the current file is good enough to become a backup.
pub fn write_atomic(path: &Path, bytes: &[u8], check: ValidFile, max_bytes: u64, backups: u32) -> Result<(), StorageError> {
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
    rotate_backups(path, check, max_bytes, backups)?;
    fs::rename(&tmp, path)?;
    sync_folder(path);
    Ok(())
}

/// Makes the rename durable where the platform needs it (Unix: fsync the folder). Best effort.
fn sync_folder(path: &Path) {
    #[cfg(unix)]
    if let Some(folder) = path.parent()
        && let Ok(handle) = fs::File::open(folder)
    {
        let _ = handle.sync_all();
    }
    #[cfg(not(unix))]
    let _ = path;
}

#[cfg(test)]
mod tests {
    use super::super::envelope::seal;
    use super::*;

    const MAX: u64 = 1 << 20;

    fn file(payload: &str) -> Vec<u8> {
        seal("game", 1, "0.1.0", payload.as_bytes())
    }

    fn game(bytes: &[u8]) -> bool {
        is_envelope_of(bytes, "game")
    }

    fn read(path: &Path, backups: u32) -> Result<VerifiedFile, StorageError> {
        read_verified(path, "game", MAX, backups)
    }

    #[test]
    fn writes_replace_and_rotate_backups() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("saves").join("slot_0.sav");
        assert_eq!(read(&path, 2), Err(StorageError::NotFound));
        for generation in 1..=4 {
            write_atomic(&path, &file(&format!("gen {generation}")), game, MAX, 2).expect("write");
        }
        assert_eq!(read(&path, 2).expect("main").payload, b"gen 4");
        assert_eq!(read_one(&backup_path(&path, 1), "game", MAX).expect("bak1").1, b"gen 3");
        assert_eq!(read_one(&backup_path(&path, 2), "game", MAX).expect("bak2").1, b"gen 2");
        assert!(!backup_path(&path, 3).exists(), "only two backups are kept");
        assert!(!sibling(&path, ".tmp").exists() && !sibling(&path, ".bak.tmp").exists());
    }

    #[test]
    fn a_crash_leftover_tmp_is_ignored() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("slot_1.sav");
        write_atomic(&path, &file("good"), game, MAX, 1).expect("write");
        // A crash in the middle of the next save: a half-written temp file stays behind.
        let half = file("newer progress");
        fs::write(sibling(&path, ".tmp"), half.get(..half.len() / 2).expect("half")).expect("leftover");
        assert_eq!(read(&path, 1).expect("previous save").payload, b"good");
        write_atomic(&path, &file("next"), game, MAX, 1).expect("the next save overwrites the leftover");
        assert_eq!(read(&path, 1).expect("main").payload, b"next");
    }

    #[test]
    fn damage_falls_back_to_a_backup_and_is_never_rotated_in() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("slot_2.sav");
        write_atomic(&path, &file("old"), game, MAX, 1).expect("write");
        write_atomic(&path, &file("new"), game, MAX, 1).expect("write");
        let mut bytes = fs::read(&path).expect("read");
        if let Some(last) = bytes.last_mut() {
            *last ^= 0x20;
        }
        fs::write(&path, &bytes).expect("damage");
        let recovered = read(&path, 1).expect("backup");
        assert_eq!((recovered.payload.as_slice(), recovered.from_backup), (b"old".as_slice(), Some(1)));
        assert!(matches!(read(&path, 0), Err(StorageError::Corrupt { .. })), "without backups the damage is reported");

        // The next save keeps the good backup and sets the damaged file aside.
        write_atomic(&path, &file("fresh"), game, MAX, 1).expect("write");
        assert_eq!(read_one(&backup_path(&path, 1), "game", MAX).expect("bak1").1, b"old");
        assert!(sibling(&path, ".corrupt-1").exists(), "damaged file kept for support");
        assert_eq!(read(&path, 1).expect("main").payload, b"fresh");
    }

    #[test]
    fn newer_files_and_oversized_files() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("slot_3.sav");
        write_atomic(&path, &file("old"), game, MAX, 1).expect("write");
        let newer = String::from_utf8_lossy(&file("from the future")).replacen("SENTINELSAVE 1", "SENTINELSAVE 7", 1);
        fs::write(&path, newer.as_bytes()).expect("newer");
        assert_eq!(read(&path, 1), Err(StorageError::UnsupportedVersion { found: 7, supported: 1 }), "no silent fallback");
        assert!(matches!(read_verified(&path, "game", 8, 0), Err(StorageError::Corrupt { .. })), "size limit");
        write_atomic(&path, &file("after downgrade"), game, MAX, 1).expect("write");
        assert!(sibling(&path, ".corrupt-1").exists(), "the newer file is kept aside, not destroyed");
    }
}
