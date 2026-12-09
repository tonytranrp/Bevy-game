//! Crash-safe file writes and verified reads (blocking: run them on `IoTaskPool`).
//!
//! [`write_atomic`] commits `bytes` to `path` so that a crash or a failure at any step leaves the slot loadable
//! and the older versions in place:
//! 1. refuse `bytes` over the size limit (a file that could never be read back is never written);
//! 2. write `<file>.tmp` in the same folder (same volume: the rename below stays a rename), flush, `sync_all`,
//!    and read it back to compare;
//! 3. stage the current `<file>`: if it passes the caller's validity check (a game save: a valid envelope with
//!    a decodable payload of a supported version; the settings file: parsable settings) it is copied to
//!    `<file>.bak.tmp`; if it is damaged or from a newer build it is copied aside as `<file>.corrupt-<n>` (kept for
//!    support, never made a backup, so it cannot push a good backup out); if it cannot be read at all (locked,
//!    no permission) the write stops here and nothing changes;
//! 4. `std::fs::rename(<file>.tmp, <file>)`, which replaces the target in one step. On Windows (Rust 1.97) that is
//!    `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` (falling back to `FileRenameInfoEx` with POSIX semantics), a
//!    same-volume metadata operation; on Unix `rename(2)`, atomic by POSIX, after which the folder is synced.
//!    If the rename fails (e.g. the file is held open by another program) the staged copy is dropped and the
//!    backups are untouched;
//! 5. only then rotate the backups: `<file>.bak<k>` -> `<file>.bak<k+1>` (the oldest falls off) and the staged
//!    copy becomes `<file>.bak1`.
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

/// Step 5 of the module doc.
fn rotate_backups(path: &Path, staged: &Path, backups: u32) -> Result<(), StorageError> {
    for k in (1..backups).rev() {
        let from = backup_path(path, k);
        if from.exists() {
            fs::rename(&from, backup_path(path, k + 1))?;
        }
    }
    fs::rename(staged, backup_path(path, 1))?;
    Ok(())
}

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
    let staged = stage_current(path, check, max_bytes, backups)?;
    if let Err(error) = fs::rename(&tmp, path) {
        if let Staged::Backup(copy) = &staged {
            let _ = fs::remove_file(copy);
        }
        return Err(error.into());
    }
    sync_folder(path);
    if let Staged::Backup(copy) = staged {
        // The new file is committed; a failed rotation only costs a backup, so it is logged, not returned.
        if let Err(error) = rotate_backups(path, &copy, backups) {
            bevy::log::warn!("{}: backups not rotated: {error}", path.display());
        }
    }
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
        open(bytes, "game").is_ok()
    }

    /// The payload and the backup used, through the generic reader.
    fn read(path: &Path, backups: u32) -> Result<(Vec<u8>, Option<u32>), StorageError> {
        read_first_valid(path, "game", MAX, backups, |_, payload| Ok(payload.to_vec()))
    }

    fn payload(path: &Path) -> Vec<u8> {
        read_one(path, "game", MAX).map(|(_, payload)| payload).unwrap_or_default()
    }

    #[test]
    fn writes_replace_and_rotate_backups() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("saves").join("slot_0.sav");
        assert_eq!(read(&path, 2), Err(StorageError::NotFound));
        for generation in 1..=4 {
            write_atomic(&path, &file(&format!("gen {generation}")), game, MAX, 2).expect("write");
        }
        assert_eq!(read(&path, 2), Ok((b"gen 4".to_vec(), None)));
        assert_eq!(payload(&backup_path(&path, 1)), b"gen 3");
        assert_eq!(payload(&backup_path(&path, 2)), b"gen 2");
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
        fs::write(sibling(&path, ".bak.tmp"), b"half a backup").expect("leftover");
        assert_eq!(read(&path, 1), Ok((b"good".to_vec(), None)), "the previous save still loads");
        write_atomic(&path, &file("next"), game, MAX, 1).expect("the next save overwrites the leftovers");
        assert_eq!(read(&path, 1), Ok((b"next".to_vec(), None)));
        assert_eq!(payload(&backup_path(&path, 1)), b"good");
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
        assert_eq!(read(&path, 1), Ok((b"old".to_vec(), Some(1))));
        assert!(matches!(read(&path, 0), Err(StorageError::Corrupt { .. })), "without backups the damage is reported");

        // The next save keeps the good backup and keeps a copy of the damaged file for support.
        write_atomic(&path, &file("fresh"), game, MAX, 1).expect("write");
        assert_eq!(payload(&backup_path(&path, 1)), b"old");
        assert_eq!(fs::read(sibling(&path, ".corrupt-1")).ok(), Some(bytes), "damaged file kept for support");
        assert_eq!(read(&path, 1), Ok((b"fresh".to_vec(), None)));
    }

    #[test]
    fn a_payload_that_does_not_decode_falls_back_too() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("slot_5.sav");
        write_atomic(&path, &file("good"), game, MAX, 1).expect("write");
        write_atomic(&path, &file("bad payload"), game, MAX, 1).expect("write");
        let decoded = read_first_valid(&path, "game", MAX, 1, |_, payload| {
            if payload == b"good" { Ok("decoded") } else { Err(StorageError::Corrupt { reason: "bad".to_owned() }) }
        });
        assert_eq!(decoded, Ok(("decoded", Some(1))));
    }

    #[test]
    fn newer_and_oversized_files() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("slot_3.sav");
        write_atomic(&path, &file("old"), game, MAX, 1).expect("write");
        let newer = String::from_utf8_lossy(&file("from the future")).replacen("SENTINELSAVE 1", "SENTINELSAVE 7", 1);
        fs::write(&path, newer.as_bytes()).expect("newer");
        assert_eq!(
            read(&path, 1),
            Err(StorageError::UnsupportedVersion { found: 7, supported: 1 }),
            "no silent fallback"
        );
        assert!(
            matches!(read_first_valid(&path, "game", 8, 0, |_, _| Ok(())), Err(StorageError::Corrupt { .. })),
            "size limit"
        );
        write_atomic(&path, &file("after downgrade"), game, MAX, 1).expect("write");
        assert_eq!(
            fs::read(sibling(&path, ".corrupt-1")).ok(),
            Some(newer.into_bytes()),
            "the newer file is kept, not destroyed"
        );
        assert!(!backup_path(&path, 1).exists(), "and never became a backup");

        let big = file(&"x".repeat(2000));
        assert!(
            matches!(write_atomic(&path, &big, game, 1024, 1), Err(StorageError::Corrupt { .. })),
            "never write what cannot be read"
        );
        assert_eq!(read(&path, 1), Ok((b"after downgrade".to_vec(), None)), "the slot is unchanged");
    }

    #[test]
    fn a_failed_commit_changes_nothing() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("slot_4.sav");
        write_atomic(&path, &file("one"), game, MAX, 2).expect("write");
        write_atomic(&path, &file("two"), game, MAX, 2).expect("write");
        // The current file cannot be read (a folder in its place stands in for a file locked by another program):
        // the write stops before anything moves.
        let blocked = dir.path().join("slot_blocked.sav");
        fs::create_dir_all(&blocked).expect("folder");
        assert!(write_atomic(&blocked, &file("never"), game, MAX, 2).is_err());
        assert!(!backup_path(&blocked, 1).exists() && !sibling(&blocked, ".bak.tmp").exists());
        assert_eq!(read(&path, 2), Ok((b"two".to_vec(), None)));
        assert_eq!(payload(&backup_path(&path, 1)), b"one");
    }
}
