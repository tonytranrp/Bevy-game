//! Summary statistics over frame samples (milliseconds): mean, max, percentiles. Pure.

use crate::utils::math::cast::{f64_to_u64_saturating, usize_to_f64};

/// Summary of one series of samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleStats {
    /// Number of finite samples used.
    pub count: usize,
    pub min: f64,
    pub mean: f64,
    pub max: f64,
    /// 50th / 95th / 99th percentile (nearest rank).
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
}

/// The `p`-th percentile (0..=100) by nearest rank of already sorted, finite samples:
/// the smallest sample with at least `p` % of the samples at or below it. `None` when empty.
pub fn percentile_sorted(sorted: &[f64], p: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let p = if p.is_finite() { p.clamp(0.0, 100.0) } else { 100.0 };
    let n = usize_to_f64(sorted.len());
    // Nearest rank: ceil(p / 100 * n), at least 1.
    let rank = usize::try_from(f64_to_u64_saturating((p / 100.0 * n).ceil())).unwrap_or(usize::MAX).max(1);
    sorted.get(rank - 1).copied().or_else(|| sorted.last().copied())
}

/// Statistics of `samples` (non-finite samples are ignored). `None` when nothing is left.
pub fn stats(samples: &[f64]) -> Option<SampleStats> {
    let mut sorted: Vec<f64> = samples.iter().copied().filter(|value| value.is_finite()).collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(f64::total_cmp);
    let sum: f64 = sorted.iter().sum();
    Some(SampleStats {
        count: sorted.len(),
        min: *sorted.first()?,
        mean: sum / usize_to_f64(sorted.len()),
        max: *sorted.last()?,
        p50: percentile_sorted(&sorted, 50.0)?,
        p95: percentile_sorted(&sorted, 95.0)?,
        p99: percentile_sorted(&sorted, 99.0)?,
    })
}

/// What hiding some content saved: statistic by statistic, `with - without`, clamped at 0 (an ablation
/// cost; percentiles of two runs subtract only approximately, so read p50 and mean first). The count is
/// the smaller of the two.
pub fn ablation_cost(with: &SampleStats, without: &SampleStats) -> SampleStats {
    let cost = |a: f64, b: f64| (a - b).max(0.0);
    SampleStats {
        count: with.count.min(without.count),
        min: cost(with.min, without.min),
        mean: cost(with.mean, without.mean),
        max: cost(with.max, without.max),
        p50: cost(with.p50, without.p50),
        p95: cost(with.p95, without.p95),
        p99: cost(with.p99, without.p99),
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn ablation_cost_subtracts_and_never_goes_negative() {
        let with = stats(&[10.0, 11.0, 12.0]).expect("stats");
        let without = stats(&[7.0, 8.0, 13.0, 14.0]).expect("stats");
        let cost = ablation_cost(&with, &without);
        assert_exact_eq!(cost.min, 3.0);
        assert_exact_eq!(cost.max, 0.0);
        assert_eq!(cost.count, 3);
    }

    #[test]
    fn percentiles_by_nearest_rank() {
        let sorted: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(percentile_sorted(&sorted, 50.0), Some(50.0));
        assert_eq!(percentile_sorted(&sorted, 95.0), Some(95.0));
        assert_eq!(percentile_sorted(&sorted, 99.0), Some(99.0));
        assert_eq!(percentile_sorted(&sorted, 100.0), Some(100.0));
        assert_eq!(percentile_sorted(&sorted, 0.0), Some(1.0));
        assert_eq!(percentile_sorted(&[7.0], 99.0), Some(7.0));
        assert_eq!(percentile_sorted(&[], 50.0), None);
        assert_eq!(percentile_sorted(&[1.0, 2.0], f64::NAN), Some(2.0));
    }

    #[test]
    fn stats_of_known_samples() {
        let s = stats(&[4.0, 2.0, f64::NAN, 6.0, 8.0, f64::INFINITY]).expect("samples");
        assert_eq!(s.count, 4);
        assert_exact_eq!(s.min, 2.0);
        assert_exact_eq!(s.max, 8.0);
        assert_exact_eq!(s.mean, 5.0);
        assert_exact_eq!(s.p50, 4.0);
        assert_exact_eq!(s.p99, 8.0);
        assert!(stats(&[]).is_none());
        assert!(stats(&[f64::NAN]).is_none());
    }

    proptest! {
        #[test]
        fn percentiles_stay_in_range_and_grow_with_p(
            samples in prop::collection::vec(0.0f64..100.0, 1..200),
            a in 0.0f64..=100.0,
            b in 0.0f64..=100.0,
        ) {
            let s = stats(&samples).expect("finite samples");
            prop_assert!(s.min <= s.p50 && s.p50 <= s.p95 && s.p95 <= s.p99 && s.p99 <= s.max);
            prop_assert!(s.min <= s.mean + 1e-9 && s.mean <= s.max + 1e-9);
            let mut sorted = samples.clone();
            sorted.sort_by(f64::total_cmp);
            let (low, high) = if a <= b { (a, b) } else { (b, a) };
            let pl = percentile_sorted(&sorted, low).expect("value");
            let ph = percentile_sorted(&sorted, high).expect("value");
            prop_assert!(pl <= ph, "percentile is monotonic in p");
            prop_assert!(sorted.contains(&pl), "nearest rank returns a real sample");
        }
    }
}
