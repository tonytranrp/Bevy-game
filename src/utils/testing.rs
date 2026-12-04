//! Test-only helpers shared by every layer's tests.

use std::fmt::Debug;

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

#[cfg(test)]
mod tests {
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
