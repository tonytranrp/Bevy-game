//! Performance budgets as data and their verdicts: a measured statistic of a series compared
//! with a limit gives PASS, FAIL or NOT MEASURED. Pure (no ECS); the runner is
//! `scene/diagnostics` (dev feature), the numbers are in `assets/config/perf_budget.ron`.

use std::fmt;

use super::stats::SampleStats;

/// Which statistic of a series a budget limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Statistic {
    Mean,
    P95,
    P99,
    Max,
}

impl Statistic {
    /// The statistic's value in `stats`.
    pub fn of(self, stats: &SampleStats) -> f64 {
        match self {
            Self::Mean => stats.mean,
            Self::P95 => stats.p95,
            Self::P99 => stats.p99,
            Self::Max => stats.max,
        }
    }

    /// Short name for report lines.
    pub fn label(self) -> &'static str {
        match self {
            Self::Mean => "mean",
            Self::P95 => "p95",
            Self::P99 => "p99",
            Self::Max => "max",
        }
    }
}

/// Outcome of one budget line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Verdict {
    /// Measured within the limit.
    Pass { value: f64 },
    /// Measured above the limit.
    Fail { value: f64 },
    /// No samples (e.g. GPU timings unsupported on this backend, or no matching pass).
    /// Never counted as a pass.
    NotMeasured,
}

impl Verdict {
    /// Compares `stats` (if any) against `limit` with `statistic`.
    pub fn judge(stats: Option<&SampleStats>, statistic: Statistic, limit: f64) -> Self {
        let Some(stats) = stats else { return Self::NotMeasured };
        let value = statistic.of(stats);
        if value <= limit { Self::Pass { value } } else { Self::Fail { value } }
    }

    pub fn is_fail(self) -> bool {
        matches!(self, Self::Fail { .. })
    }
}

/// One report line: `PASS  gpu.shadows  p95 2.31 ms <= 3.00 ms`.
#[derive(Debug, Clone, PartialEq)]
pub struct BudgetLine {
    /// Budget name, e.g. `gpu.shadows`.
    pub name: String,
    /// Where it was measured (camera spot name).
    pub spot: String,
    pub statistic: Statistic,
    pub limit: f64,
    pub verdict: Verdict,
}

impl fmt::Display for BudgetLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let stat = self.statistic.label();
        match self.verdict {
            Verdict::Pass { value } => {
                write!(f, "PASS  {} @ {}: {stat} {value:.2} ms <= {:.2} ms", self.name, self.spot, self.limit)
            }
            Verdict::Fail { value } => {
                write!(f, "FAIL  {} @ {}: {stat} {value:.2} ms > {:.2} ms", self.name, self.spot, self.limit)
            }
            Verdict::NotMeasured => {
                write!(f, "N/A   {} @ {}: not measured (limit {:.2} ms)", self.name, self.spot, self.limit)
            }
        }
    }
}

/// Sum of the GPU span times whose name contains any of `patterns` (case-insensitive), from
/// `(span path, milliseconds)` pairs of one frame. Only top-level spans count (no `/` in the
/// path), so nested spans are never counted twice. `None` when no span matches.
pub fn sum_matching_spans<'a>(spans: impl IntoIterator<Item = (&'a str, f64)>, patterns: &[String]) -> Option<f64> {
    let mut total = None;
    for (path, ms) in spans {
        if path.contains('/') || !ms.is_finite() {
            continue;
        }
        let lower = path.to_ascii_lowercase();
        let matches =
            patterns.is_empty() || patterns.iter().any(|pattern| lower.contains(&pattern.to_ascii_lowercase()));
        if matches {
            total = Some(total.unwrap_or(0.0) + ms);
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::utils::diagnostics::stats::stats;

    #[test]
    fn verdicts() {
        let s = stats(&[1.0, 2.0, 3.0, 10.0]).expect("samples");
        assert_eq!(Verdict::judge(Some(&s), Statistic::Mean, 4.0), Verdict::Pass { value: 4.0 });
        assert_eq!(Verdict::judge(Some(&s), Statistic::Max, 4.0), Verdict::Fail { value: 10.0 });
        assert_eq!(Verdict::judge(None, Statistic::P95, 4.0), Verdict::NotMeasured);
        assert!(!Verdict::NotMeasured.is_fail());
    }

    #[test]
    fn report_lines_read_well() {
        let line = BudgetLine {
            name: "gpu.shadows".into(),
            spot: "valley".into(),
            statistic: Statistic::P95,
            limit: 3.0,
            verdict: Verdict::Fail { value: 3.5 },
        };
        assert_eq!(line.to_string(), "FAIL  gpu.shadows @ valley: p95 3.50 ms > 3.00 ms");
        let na = BudgetLine { verdict: Verdict::NotMeasured, ..line };
        assert_eq!(na.to_string(), "N/A   gpu.shadows @ valley: not measured (limit 3.00 ms)");
    }

    #[test]
    fn span_sums_use_top_level_matches_only() {
        let spans = [
            ("shadow_pass_directional", 1.0),
            ("shadow_pass_directional/cascade_0", 0.4),
            ("main_opaque_pass_3d", 2.0),
            ("tonemapping", 0.3),
            ("Bloom", 0.2),
            ("broken", f64::NAN),
        ];
        let p = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(sum_matching_spans(spans, &p(&["shadow"])), Some(1.0));
        assert_eq!(sum_matching_spans(spans, &p(&["tonemap", "bloom"])), Some(0.5));
        assert_eq!(sum_matching_spans(spans, &p(&["water"])), None);
        assert_eq!(sum_matching_spans(spans, &[]), Some(3.5), "no pattern = every top-level span");
    }

    proptest! {
        #[test]
        fn pass_and_fail_split_at_the_limit(samples in prop::collection::vec(0.0f64..50.0, 1..100), limit in 0.0f64..50.0) {
            let s = stats(&samples).expect("finite");
            for statistic in [Statistic::Mean, Statistic::P95, Statistic::P99, Statistic::Max] {
                match Verdict::judge(Some(&s), statistic, limit) {
                    Verdict::Pass { value } => prop_assert!(value <= limit),
                    Verdict::Fail { value } => prop_assert!(value > limit),
                    Verdict::NotMeasured => prop_assert!(false, "measured series"),
                }
            }
        }
    }
}
