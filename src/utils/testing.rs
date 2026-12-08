//! Test-only helpers shared by every layer's tests.

use std::fmt::Debug;
use std::io::Read;
use std::path::Path;

/// `assert_eq!` for floats (and values holding floats: vectors, arrays, options, ranges) where
/// the exact value is the point of the test: clamps that must land on their bound, constants
/// passed through unchanged, results exact by construction. Same comparison and message as
/// `assert_eq!`; the name tells `clippy::float_cmp` readers the exactness is intended.
/// For computed values that only need to be close, compare with a tolerance instead.
macro_rules! assert_exact_eq {
    ($left:expr, $right:expr $(,)?) => {
        $crate::utils::testing::check_exact_eq(&$left, &$right, format_args!(""))
    };
    ($left:expr, $right:expr, $($message:tt)+) => {
        $crate::utils::testing::check_exact_eq(&$left, &$right, format_args!($($message)+))
    };
}
pub(crate) use assert_exact_eq;

/// The comparison behind [`assert_exact_eq!`].
#[track_caller]
pub fn check_exact_eq<T: PartialEq + Debug + ?Sized>(left: &T, right: &T, message: std::fmt::Arguments<'_>) {
    assert!(left == right, "assertion `left == right` failed (exact) {message}\n  left: {left:?}\n right: {right:?}");
}

/// First bytes of a Git LFS pointer file (what a checkout without LFS data holds instead of
/// the real binary).
pub const LFS_POINTER_PREFIX: &[u8] = b"version https://git-lfs";

/// True when `bytes` are a Git LFS pointer instead of real file content.
pub fn is_lfs_pointer_bytes(bytes: &[u8]) -> bool {
    bytes.starts_with(LFS_POINTER_PREFIX)
}

/// True when the file at `path` exists and is a Git LFS pointer (the checkout has no LFS data,
/// as in CI, which checks out with `lfs: false`).
pub fn is_lfs_pointer(path: &Path) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 32];
    let Ok(read) = file.read(&mut head) else {
        return false;
    };
    head.get(..read).is_some_and(is_lfs_pointer_bytes)
}

/// For tests that need a Git LFS binary (`.glb`, `.blend`, `.r16`, terrain `.png`): true when the
/// real file is there. When it is missing or only an LFS pointer, prints why the test is skipped
/// and returns false; the test then returns early. Never weakens a check when the file is present.
pub fn lfs_asset_available(path: &Path) -> bool {
    if !path.exists() {
        println!("skipped: {} is missing (Git LFS data not checked out?)", path.display());
        return false;
    }
    if is_lfs_pointer(path) {
        println!("skipped: {} is a Git LFS pointer (run `git lfs pull` to test with the real file)", path.display());
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const POINTER: &str = "version https://git-lfs.github.com/spec/v1\noid sha256:85f56d6148\nsize 123456\n";
    const GLB_HEAD: &[u8] = b"glTF\x02\0\0\0";

    #[test]
    fn lfs_pointer_text_is_recognised() {
        assert!(is_lfs_pointer_bytes(POINTER.as_bytes()));
        assert!(!is_lfs_pointer_bytes(GLB_HEAD));
        assert!(!is_lfs_pointer_bytes(b""));
        assert!(!is_lfs_pointer_bytes(b"version https://example.com"));
    }

    #[test]
    fn lfs_pointer_files_missing_files_and_real_files() {
        let dir = tempfile::tempdir().expect("temp dir");
        let pointer = dir.path().join("rig.glb");
        std::fs::write(&pointer, POINTER).expect("write pointer");
        let real = dir.path().join("real.glb");
        std::fs::write(&real, GLB_HEAD).expect("write real");
        let missing = dir.path().join("missing.glb");

        assert!(is_lfs_pointer(&pointer));
        assert!(!is_lfs_pointer(&real));
        assert!(!is_lfs_pointer(&missing));
        assert!(!lfs_asset_available(&pointer));
        assert!(!lfs_asset_available(&missing));
        assert!(lfs_asset_available(&real));
    }

    #[test]
    fn exact_eq_passes_on_equal_values() {
        assert_exact_eq!(0.5f32, 0.5);
        assert_exact_eq!([0.0f32, 1.0, 0.0], [0.0, 1.0, 0.0], "array");
        assert_exact_eq!(Some(2.0f64), Some(2.0));
    }

    #[test]
    #[should_panic(expected = "exact")]
    fn exact_eq_fails_on_different_values() {
        assert_exact_eq!(0.1f64 + 0.2, 0.3);
    }
}
