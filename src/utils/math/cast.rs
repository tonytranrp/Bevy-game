//! Named numeric conversions: the only place in the game that uses lossy `as` casts.
//!
//! Std-only on purpose: `heightfield.rs` declares this file as its child module so
//! `tools/terrain_bake` (which `#[path]`-includes `heightfield.rs`) gets the same helpers;
//! `utils/math/mod.rs` re-exports it as `utils::math::cast`.
//!
//! Every helper behaves exactly like the `as` cast it replaces (Rust float -> int casts
//! truncate toward zero, saturate at the target's bounds and map NaN to 0); the names and
//! docs state the range in which the result is exact, so call sites document intent.
//! The primitive conversions carry the lint exceptions (one `as` each); the others are built
//! from them and from lossless `From` conversions. `u32_to_f32`, `f32_to_u32_saturating` and
//! `f32_to_i64_saturating` are primitives too because the terrain runs them per sample: a
//! detour through `f64` measured ~6 % slower in the unoptimised-crate dev profile.

/// `u64` -> `f64`, rounded to nearest. Exact for `n <= 2^53`.
#[expect(clippy::cast_precision_loss, reason = "the documented rounding is the conversion this helper names")]
pub fn u64_to_f64(n: u64) -> f64 {
    n as f64
}

/// `f64` -> `f32`, rounded to nearest; beyond `f32::MAX` it becomes infinite, NaN stays NaN.
#[expect(clippy::cast_possible_truncation, reason = "the documented narrowing is the conversion this helper names")]
pub fn f64_to_f32(x: f64) -> f32 {
    x as f32
}

/// `f64` -> `u64`, truncated toward zero and saturating: NaN and negatives give 0, values
/// at or above `2^64` give `u64::MAX`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Rust's float -> int cast saturates and maps NaN to 0, which is the documented behaviour"
)]
pub fn f64_to_u64_saturating(x: f64) -> u64 {
    x as u64
}

/// `f64` -> `i64`, truncated toward zero and saturating at `i64::MIN` / `i64::MAX`; NaN gives 0.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Rust's float -> int cast saturates and maps NaN to 0, which is the documented behaviour"
)]
pub fn f64_to_i64_saturating(x: f64) -> i64 {
    x as i64
}

/// `usize` -> `f64`, rounded to nearest. Exact for `n <= 2^53`.
pub fn usize_to_f64(n: usize) -> f64 {
    // usize is at most 64 bits on every supported target, so the fallback never happens.
    u64_to_f64(u64::try_from(n).unwrap_or(u64::MAX))
}

/// `u32` -> `f32`, rounded to nearest. Exact for `n <= 2^24` (16 777 216), which covers
/// every grid size, sample index and count in the game.
#[expect(clippy::cast_precision_loss, reason = "the documented rounding is the conversion this helper names")]
pub fn u32_to_f32(n: u32) -> f32 {
    n as f32
}

/// `usize` -> `f32`, rounded to nearest. Exact for `n <= 2^24` (lengths and counts).
pub fn usize_to_f32(n: usize) -> f32 {
    // Exact in f64 up to 2^53, so the result equals a direct cast in that range.
    f64_to_f32(usize_to_f64(n))
}

/// `f32` -> `u32`, truncated toward zero and saturating: NaN and negatives give 0, values
/// at or above `2^32` give `u32::MAX`. Apply `floor` / `round` / `ceil` first to choose
/// the rounding.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Rust's float -> int cast saturates and maps NaN to 0, which is the documented behaviour"
)]
pub fn f32_to_u32_saturating(x: f32) -> u32 {
    x as u32
}

/// `f32` -> `i64`, truncated toward zero and saturating; NaN gives 0.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Rust's float -> int cast saturates and maps NaN to 0, which is the documented behaviour"
)]
pub fn f32_to_i64_saturating(x: f32) -> i64 {
    x as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `assert_eq!` for exact float results. This file is also compiled by `tools/terrain_bake`, so it
    /// cannot use `crate::utils::testing::assert_exact_eq!`; same comparison, same intent.
    #[track_caller]
    fn assert_exact<T: PartialEq + std::fmt::Debug>(left: T, right: T) {
        assert!(left == right, "assertion `left == right` failed (exact)\n  left: {left:?}\n right: {right:?}");
    }

    #[test]
    fn int_to_float_is_exact_in_range() {
        assert_eq!(u32_to_f32(0).to_bits(), 0.0f32.to_bits());
        assert_exact(u32_to_f32(1536), 1536.0);
        assert_exact(u32_to_f32(1 << 24), 16_777_216.0);
        assert_exact(usize_to_f32(1537 * 1537), 2_362_369.0);
        assert_exact(usize_to_f64(1 << 53), 9_007_199_254_740_992.0);
        assert_exact(u64_to_f64(86_400), 86_400.0);
    }

    #[test]
    fn int_to_float_rounds_to_nearest_beyond_the_exact_range() {
        // The values a direct `as` cast gives (round to nearest, ties to even).
        assert_exact(u32_to_f32((1 << 24) + 1), 16_777_216.0);
        assert_exact(u32_to_f32((1 << 24) + 3), 16_777_220.0);
        assert_exact(u32_to_f32(123_456_789), 123_456_792.0);
        assert_exact(u32_to_f32(u32::MAX), 4_294_967_296.0);
        assert_exact(u64_to_f64(u64::MAX), 18_446_744_073_709_551_616.0);
        assert_exact(usize_to_f32(usize::MAX), 18_446_744_073_709_551_616.0);
    }

    #[test]
    fn float_narrowing() {
        assert_exact(f64_to_f32(0.1), 0.1f32);
        assert_exact(f64_to_f32(-2.5), -2.5);
        assert!(f64_to_f32(f64::NAN).is_nan());
        assert_exact(f64_to_f32(1e300), f32::INFINITY);
        assert_exact(f64_to_f32(-1e300), f32::NEG_INFINITY);
    }

    #[test]
    fn float_to_unsigned_truncates_and_saturates() {
        assert_eq!(f32_to_u32_saturating(0.0), 0);
        assert_eq!(f32_to_u32_saturating(2.9), 2);
        assert_eq!(f32_to_u32_saturating(-0.5), 0);
        assert_eq!(f32_to_u32_saturating(-1e9), 0);
        assert_eq!(f32_to_u32_saturating(f32::NAN), 0);
        assert_eq!(f32_to_u32_saturating(4_294_967_040.0), 4_294_967_040);
        assert_eq!(f32_to_u32_saturating(4_294_967_296.0), u32::MAX);
        assert_eq!(f32_to_u32_saturating(f32::INFINITY), u32::MAX);
        assert_eq!(f32_to_u32_saturating(f32::NEG_INFINITY), 0);
        assert_eq!(f64_to_u64_saturating(1.0e20), u64::MAX);
        assert_eq!(f64_to_u64_saturating(-3.0), 0);
        assert_eq!(f64_to_u64_saturating(f64::NAN), 0);
        assert_eq!(f64_to_u64_saturating(41.999), 41);
    }

    #[test]
    fn float_to_signed_truncates_and_saturates() {
        assert_eq!(f32_to_i64_saturating(-2.9), -2);
        assert_eq!(f32_to_i64_saturating((-2.1f32).floor()), -3);
        assert_eq!(f32_to_i64_saturating(f32::NAN), 0);
        assert_eq!(f32_to_i64_saturating(f32::INFINITY), i64::MAX);
        assert_eq!(f32_to_i64_saturating(f32::NEG_INFINITY), i64::MIN);
        assert_eq!(f64_to_i64_saturating(1e30), i64::MAX);
        assert_eq!(f64_to_i64_saturating(-1e30), i64::MIN);
        assert_eq!(f64_to_i64_saturating(-0.0), 0);
    }
}
