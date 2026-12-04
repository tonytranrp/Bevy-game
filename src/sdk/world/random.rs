//! Deterministic, counter-based random numbers for world rules (weather rolls, wind noise).
//!
//! Every draw is `f(seed, stream, index)`: a fresh `bevy_prng::WyRand` seeded from the three numbers. No
//! generator state has to be saved: a save keeps the seed and how many rolls were used, and a replay with
//! the same inputs gives the same numbers on every platform.

use bevy_prng::WyRand;
use rand::{Rng, SeedableRng};

use crate::utils::math::cast::{f64_to_i64_saturating, u64_to_f64};

/// Named streams, so two rules that share a seed never draw the same numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// Which weather comes next.
    WeatherKind,
    /// How long the next weather lasts.
    WeatherDuration,
    /// Slow wind speed variation (value noise samples).
    WindSpeed,
    /// Fast gusts (value noise samples).
    WindGust,
    /// Wind direction wander (value noise samples).
    WindDirection,
}

impl Stream {
    fn salt(self) -> u64 {
        match self {
            Self::WeatherKind => 0x5745_4154_4845_5231,
            Self::WeatherDuration => 0x5745_4154_4845_5232,
            Self::WindSpeed => 0x5749_4e44_5350_4431,
            Self::WindGust => 0x5749_4e44_4755_5354,
            Self::WindDirection => 0x5749_4e44_4449_5231,
        }
    }
}

/// `SplitMix64` finaliser: spreads the bits of a combined key.
fn mix(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// A uniformly distributed 64-bit number for `(seed, stream, index)`.
pub fn draw_u64(seed: u64, stream: Stream, index: u64) -> u64 {
    let key = mix(mix(seed ^ stream.salt()).wrapping_add(index));
    WyRand::seed_from_u64(key).next_u64()
}

/// A uniform number in `[0, 1)` for `(seed, stream, index)`.
pub fn draw_unit(seed: u64, stream: Stream, index: u64) -> f64 {
    // The top 53 bits fill an f64 mantissa exactly.
    const SCALE: f64 = 1.0 / 9_007_199_254_740_992.0; // 2^-53
    u64_to_f64(draw_u64(seed, stream, index) >> 11) * SCALE
}

/// Smooth 1D value noise in `[-1, 1]`: random samples at whole `t`, smoothstep between them.
pub fn value_noise(seed: u64, stream: Stream, t: f64) -> f64 {
    if !t.is_finite() {
        return 0.0;
    }
    let floor = t.floor();
    let frac = t - floor;
    // Negative times wrap to large indices; still deterministic.
    let index = f64_to_i64_saturating(floor).cast_unsigned();
    let a = draw_unit(seed, stream, index) * 2.0 - 1.0;
    let b = draw_unit(seed, stream, index.wrapping_add(1)) * 2.0 - 1.0;
    let s = frac * frac * (3.0 - 2.0 * frac);
    a + (b - a) * s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::math::cast::usize_to_f64;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn draws_are_deterministic_and_spread() {
        assert_eq!(draw_u64(7, Stream::WeatherKind, 3), draw_u64(7, Stream::WeatherKind, 3));
        assert_ne!(draw_u64(7, Stream::WeatherKind, 3), draw_u64(7, Stream::WeatherKind, 4));
        assert_ne!(draw_u64(7, Stream::WeatherKind, 3), draw_u64(8, Stream::WeatherKind, 3));
        assert_ne!(draw_u64(7, Stream::WeatherKind, 3), draw_u64(7, Stream::WeatherDuration, 3));

        let samples: Vec<f64> = (0..2000).map(|i| draw_unit(42, Stream::WindGust, i)).collect();
        assert!(samples.iter().all(|x| (0.0..1.0).contains(x)));
        let mean = samples.iter().sum::<f64>() / usize_to_f64(samples.len());
        assert!((mean - 0.5).abs() < 0.03, "mean {mean}");
    }

    #[test]
    fn value_noise_is_continuous_and_bounded() {
        let mut previous = value_noise(1, Stream::WindSpeed, 0.0);
        for step in 1..=4000 {
            let t = f64::from(step) * 0.005;
            let value = value_noise(1, Stream::WindSpeed, t);
            assert!((-1.0..=1.0).contains(&value));
            assert!((value - previous).abs() < 0.02, "jump at t={t}");
            previous = value;
        }
        assert_exact_eq!(value_noise(1, Stream::WindSpeed, f64::NAN), 0.0);
    }
}
