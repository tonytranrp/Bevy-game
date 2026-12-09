//! Tests of `file.rs`: atomic writes, backups, crash points, damaged / newer / read-only files, paths.

use std::fs;
use std::path::Path;

use super::envelope::{open, seal};
use super::error::StorageError;
use super::file::*;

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

/// Flips the last byte of `path` (the checksum no longer matches).
fn damage(path: &Path) {
    let mut bytes = fs::read(path).expect("read");
    if let Some(last) = bytes.last_mut() {
        *last ^= 0x20;
    }
    fs::write(path, &bytes).expect("damage");
}

/// F8: the rotation never shifts a damaged backup over a good older one.
#[test]
fn a_damaged_backup_never_pushes_a_good_one_out() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("slot_6.sav");
    for generation in 1..=3 {
        write_atomic(&path, &file(&format!("gen {generation}")), game, MAX, 2).expect("write");
    }
    // Main and `.bak1` damaged: only `.bak2` (gen 1) still loads.
    damage(&path);
    damage(&backup_path(&path, 1));
    assert_eq!(read(&path, 2), Ok((b"gen 1".to_vec(), Some(2))));

    write_atomic(&path, &file("new 1"), game, MAX, 2).expect("write");
    write_atomic(&path, &file("new 2"), game, MAX, 2).expect("write");
    assert_eq!(read(&path, 2), Ok((b"new 2".to_vec(), None)));
    assert_eq!(payload(&backup_path(&path, 1)), b"new 1");
    assert_eq!(payload(&backup_path(&path, 2)), b"gen 1", "the last good older version survives");

    // A damaged oldest backup is the gap the newer ones shift into.
    damage(&backup_path(&path, 2));
    write_atomic(&path, &file("new 3"), game, MAX, 2).expect("write");
    assert_eq!(payload(&backup_path(&path, 1)), b"new 2");
    assert_eq!(payload(&backup_path(&path, 2)), b"new 1");
    let kept = fs::read_dir(dir.path())
        .expect("list")
        .filter(|entry| entry.as_ref().is_ok_and(|entry| entry.file_name().to_string_lossy().contains(".corrupt-")))
        .count();
    assert_eq!(kept, 3, "the damaged main and both damaged backups are kept aside for support");
}

/// A crash (or power cut) at any step of a write leaves the slot loadable: the old version before the commit,
/// the new one after it; the next write cleans up and works; no backup of value is lost before the commit.
#[test]
fn a_crash_at_any_step_keeps_the_slot_loadable() {
    let steps = [Step::TmpWritten, Step::Staged, Step::Committed, Step::Rotated(1), Step::Done];
    for (n, step) in steps.into_iter().enumerate() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join(format!("slot_{n}.sav"));
        for generation in 1..=3 {
            write_atomic(&path, &file(&format!("gen {generation}")), game, MAX, 2).expect("write");
        }
        CRASH_AT.with(|crash| crash.set(Some(step)));
        let crashed =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| write_atomic(&path, &file("new"), game, MAX, 2)));
        CRASH_AT.with(|crash| crash.set(None));
        assert!(crashed.is_err(), "{step:?}: the crash point was reached");

        let committed = !matches!(step, Step::TmpWritten | Step::Staged);
        let expected: &[u8] = if committed { b"new" } else { b"gen 3" };
        assert_eq!(read(&path, 2), Ok((expected.to_vec(), None)), "{step:?}");
        if !committed {
            assert_eq!(payload(&backup_path(&path, 1)), b"gen 2", "{step:?}: backups untouched");
            assert_eq!(payload(&backup_path(&path, 2)), b"gen 1", "{step:?}: backups untouched");
        }
        // Damage the main file: some older version still loads, whatever the step.
        damage(&path);
        assert!(read(&path, 2).is_ok_and(|(_, backup)| backup.is_some()), "{step:?}: a backup loads");

        // The next writes work over the leftovers (the damaged main is set aside, so the staged copy of the
        // second write replaces any old `.bak.tmp`) and leave a clean, rotated slot.
        write_atomic(&path, &file("after 1"), game, MAX, 2).expect("write after the crash");
        write_atomic(&path, &file("after 2"), game, MAX, 2).expect("write after the crash");
        assert_eq!(read(&path, 2), Ok((b"after 2".to_vec(), None)), "{step:?}");
        assert_eq!(payload(&backup_path(&path, 1)), b"after 1", "{step:?}");
        assert!(!sibling(&path, ".tmp").exists() && !sibling(&path, ".bak.tmp").exists(), "{step:?}");
    }
}

/// Player folders with non-ASCII names, spaces and very long paths (Windows: over the old 260-character
/// `MAX_PATH`; std switches to verbatim `\?\` paths on its own) write, rotate and read like any other.
#[test]
fn unicode_and_long_paths_work() {
    let dir = tempfile::tempdir().expect("temp dir");
    let unicode = dir.path().join("Jöhn Dœ 存档 Сохранения").join("saves");
    let mut long = dir.path().to_path_buf();
    while long.as_os_str().len() < 300 {
        long.push("a_rather_long_folder_name_0123456789");
    }
    for folder in [unicode, long] {
        let path = folder.join("slot_0.sav");
        write_atomic(&path, &file("one"), game, MAX, 1).expect("write");
        write_atomic(&path, &file("two"), game, MAX, 1).expect("write again");
        assert_eq!(read(&path, 1), Ok((b"two".to_vec(), None)), "{}", path.display());
        assert_eq!(payload(&backup_path(&path, 1)), b"one");
    }
}

/// A read-only slot file (copied from a backup medium, or locked down by the player): on Windows the
/// replace is refused and nothing changes; where the platform allows it (Unix: the folder decides) the
/// write succeeds. Either way the slot stays loadable and holds one whole version.
#[test]
fn a_read_only_slot_file_is_never_half_replaced() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("slot_8.sav");
    write_atomic(&path, &file("old"), game, MAX, 1).expect("write");
    let mut permissions = fs::metadata(&path).expect("metadata").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions.clone()).expect("read-only");
    let result = write_atomic(&path, &file("new"), game, MAX, 1);
    let expected: &[u8] = if result.is_ok() { b"new" } else { b"old" };
    assert_eq!(read(&path, 1), Ok((expected.to_vec(), None)), "{result:?}");
    if result.is_err() {
        assert!(matches!(result, Err(StorageError::Io { .. })), "{result:?}");
        assert!(!backup_path(&path, 1).exists() && !sibling(&path, ".bak.tmp").exists(), "backups untouched");
    }
    #[expect(clippy::permissions_set_readonly_false, reason = "undo the test's read-only flag for the cleanup")]
    permissions.set_readonly(false);
    let _ = fs::set_permissions(&path, permissions);
}

/// F9: the sync primitives the writer relies on work on this platform (file contents and folder entries).
#[test]
fn files_and_folders_can_be_synced() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("slot_7.sav");
    fs::write(&path, b"data").expect("write");
    assert_eq!(sync_file(&path), Ok(()));
    assert_eq!(sync_folder_of(&path), Ok(()));
    assert_eq!(sync_folder_of(Path::new("relative_file.sav")), Ok(()), "no folder part: nothing to sync");
    assert_eq!(sync_file(&dir.path().join("missing")), Err(StorageError::NotFound));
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
    assert_eq!(read(&path, 1), Err(StorageError::UnsupportedVersion { found: 7, supported: 1 }), "no silent fallback");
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
