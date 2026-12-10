//! Performance budget from `assets/config/perf_budget.ron` ([`PerfBudget`]): the numbers of the
//! tech plan's budget table (`Design/Environment Design/06_tech_plan.md`), the camera spots to
//! visit and the warm-up / sample lengths of the dev perf harness (`scene/diagnostics`).
//! Embedded at compile time and validated by the shared loader ([`super::embedded`]). There is
//! no fallback: an invalid budget inserts [`PerfBudgetError`] and the harness refuses to run.

use bevy::prelude::*;
use serde::Deserialize;

use super::embedded::{EmbeddedConfig, install_config, parse_ron};
use crate::utils::diagnostics::budget::Statistic;

const PERF_RON: &str = include_str!("../../../assets/config/perf_budget.ron");

/// Schema version this build reads.
const VERSION: u32 = 1;

/// Statistic names in the file (mapped to [`Statistic`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum StatisticName {
    Mean,
    P95,
    P99,
    Max,
}

impl StatisticName {
    /// The pure statistic.
    pub fn statistic(self) -> Statistic {
        match self {
            Self::Mean => Statistic::Mean,
            Self::P95 => Statistic::P95,
            Self::P99 => Statistic::P99,
            Self::Max => Statistic::Max,
        }
    }
}

/// One limit: a statistic of a series must stay at or below `limit_ms`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Limit {
    pub statistic: StatisticName,
    pub limit_ms: f32,
}

/// Content the harness can hide to measure what it costs (ablation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum ContentGroup {
    /// Every terrain root (chunks, LODs; their shadows included).
    Terrain,
    /// The player's body (Sentinel levels + shadow proxy, or the capsule).
    PlayerBody,
    /// Grass fields (and later trees / rocks).
    Foliage,
    /// Lake and river surfaces.
    Water,
}

/// One item of the GPU split.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GpuItem {
    /// Report name, e.g. `shadows`.
    pub name: String,
    pub limit_ms: f32,
    /// Substrings of render pass names that make up this item (empty = not measurable by pass).
    pub passes: Vec<String>,
    /// Content drawn inside the shared passes, measured by hiding it: cost = GPU total with it - without it
    /// (same spot, same frames count). Exclusive with `passes`.
    #[serde(default)]
    pub ablate: Option<ContentGroup>,
}

/// The whole budget.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
pub struct PerfBudget {
    /// Schema version (1).
    pub version: u32,
    /// Frames to wait at each spot before sampling.
    pub warmup_frames: u32,
    /// Frames sampled at each spot.
    pub sample_frames: u32,
    /// Seconds to wait for the terrain before measuring anyway.
    pub terrain_timeout_secs: f32,
    /// Fixed camera spots (`camera.ron` `spots` indices) to visit.
    pub spots: Vec<usize>,
    pub frame: Limit,
    pub cpu_main: Limit,
    pub gpu_total: Limit,
    pub gpu: Vec<GpuItem>,
    /// Planned GPU headroom (reported).
    pub gpu_headroom_ms: f32,
    /// Also measure the gameplay orbit camera (behind the player) after the fixed spots.
    #[serde(default)]
    pub orbit_spot: bool,
    /// Frames to wait after hiding / showing content for an ablation before sampling again.
    #[serde(default = "default_ablation_warmup")]
    pub ablation_warmup_frames: u32,
}

fn default_ablation_warmup() -> u32 {
    30
}

/// Why the budget file was rejected.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PerfBudgetErrorKind {
    /// The RON text does not match the schema.
    #[error("cannot parse perf budget: {0}")]
    Parse(String),
    /// Only version 1 exists.
    #[error("unsupported perf budget version {0}")]
    Version(u32),
    /// A number is out of range or a list is empty.
    #[error("invalid value in perf budget: {0}")]
    BadValue(String),
}

/// Present instead of [`PerfBudget`] when the embedded file is invalid.
#[derive(Resource, Debug, Clone)]
pub struct PerfBudgetError(pub PerfBudgetErrorKind);

fn bad(what: impl Into<String>) -> PerfBudgetErrorKind {
    PerfBudgetErrorKind::BadValue(what.into())
}

fn positive_ms(value: f32) -> bool {
    value.is_finite() && value > 0.0 && value <= 1000.0
}

impl PerfBudget {
    /// Camera positions to visit: the fixed spots, then the orbit camera when asked.
    pub fn visit_count(&self) -> usize {
        self.spots.len() + usize::from(self.orbit_spot)
    }

    /// The fixed spot of visit `index` (`None` = the orbit camera, or out of range).
    pub fn fixed_spot(&self, index: usize) -> Option<usize> {
        self.spots.get(index).copied()
    }

    /// Every rule. Pure.
    pub fn validate(&self) -> Result<(), PerfBudgetErrorKind> {
        if self.version != VERSION {
            return Err(PerfBudgetErrorKind::Version(self.version));
        }
        if !(1..=100_000).contains(&self.sample_frames) || self.warmup_frames > 100_000 {
            return Err(bad("sample_frames must be 1..=100000, warmup_frames at most 100000"));
        }
        if !(self.terrain_timeout_secs.is_finite() && self.terrain_timeout_secs >= 0.0) {
            return Err(bad("terrain_timeout_secs must be >= 0"));
        }
        if self.spots.is_empty() {
            return Err(bad("spots must not be empty"));
        }
        for (name, limit) in [("frame", self.frame), ("cpu_main", self.cpu_main), ("gpu_total", self.gpu_total)] {
            if !positive_ms(limit.limit_ms) {
                return Err(bad(format!("{name}.limit_ms must be in (0, 1000]")));
            }
        }
        let mut names = std::collections::HashSet::new();
        for item in &self.gpu {
            if item.name.is_empty() || !item.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(bad(format!("gpu item name {:?} must be a-z 0-9 _", item.name)));
            }
            if !names.insert(item.name.as_str()) {
                return Err(bad(format!("duplicate gpu item {:?}", item.name)));
            }
            if !positive_ms(item.limit_ms) || item.passes.iter().any(String::is_empty) {
                return Err(bad(format!("gpu.{}: limit in (0, 1000], no empty pass names", item.name)));
            }
            if item.ablate.is_some() && !item.passes.is_empty() {
                return Err(bad(format!("gpu.{}: ablate and passes are exclusive", item.name)));
            }
        }
        if !(self.gpu_headroom_ms.is_finite() && self.gpu_headroom_ms >= 0.0) {
            return Err(bad("gpu_headroom_ms must be >= 0"));
        }
        Ok(())
    }

    /// Sum of the GPU split plus headroom (should equal the frame budget).
    pub fn gpu_split_total_ms(&self) -> f32 {
        self.gpu.iter().map(|item| item.limit_ms).sum::<f32>() + self.gpu_headroom_ms
    }
}

impl EmbeddedConfig for PerfBudget {
    const CONFIG_NAME: &'static str = "perf budget";
    type Error = PerfBudgetErrorKind;
    type ErrorResource = PerfBudgetError;

    fn config_text() -> &'static str {
        PERF_RON
    }

    fn parse_config(text: &str) -> Result<Self, PerfBudgetErrorKind> {
        let budget: Self = parse_ron(text).map_err(PerfBudgetErrorKind::Parse)?;
        budget.validate()?;
        Ok(budget)
    }

    fn config_fallback() -> Option<Self> {
        None
    }

    fn error_resource(error: PerfBudgetErrorKind) -> PerfBudgetError {
        PerfBudgetError(error)
    }
}

/// Inserts [`PerfBudget`], or [`PerfBudgetError`] when the embedded file is invalid.
pub fn plugin(app: &mut App) {
    install_config::<PerfBudget>(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::embedded::testing::{
        assert_broken_text_installs_error_and_fallback, assert_embedded_is_valid,
    };

    #[test]
    fn embedded_budget_matches_the_tech_plan() {
        let budget = assert_embedded_is_valid::<PerfBudget>();
        assert!((budget.frame.limit_ms - 16.6).abs() < 1e-4);
        assert!((budget.cpu_main.limit_ms - 8.0).abs() < 1e-4);
        // 3.0 + 1.5 + 4.5 + 2.5 + 1.0 + 1.5 + 1.5 + 1.1 headroom = 16.6 ms (06_tech_plan.md).
        assert!((budget.gpu_split_total_ms() - 16.6).abs() < 1e-3, "{}", budget.gpu_split_total_ms());
        assert_eq!(budget.gpu.len(), 7);
        assert!(budget.gpu.iter().any(|item| item.name == "shadows" && (item.limit_ms - 3.0).abs() < 1e-4));
        let ablated = |name: &str| budget.gpu.iter().find(|item| item.name == name).and_then(|item| item.ablate);
        assert_eq!(ablated("terrain"), Some(ContentGroup::Terrain));
        assert_eq!(ablated("grass_trees_rocks"), Some(ContentGroup::Foliage));
        assert_eq!(ablated("water"), Some(ContentGroup::Water));
        assert_eq!(ablated("structures_props_characters"), Some(ContentGroup::PlayerBody));
    }

    #[test]
    fn broken_text_gives_error_and_no_budget() {
        let message = assert_broken_text_installs_error_and_fallback::<PerfBudget>();
        assert!(message.starts_with("cannot parse perf budget"), "{message}");
    }

    #[test]
    fn out_of_range_values_are_rejected_with_a_reason() {
        let base = assert_embedded_is_valid::<PerfBudget>();
        let cases: Vec<(&str, fn(&mut PerfBudget))> = vec![
            ("sample_frames", |b| b.sample_frames = 0),
            ("terrain_timeout_secs", |b| b.terrain_timeout_secs = f32::NAN),
            ("spots", |b| b.spots.clear()),
            ("frame.limit_ms", |b| b.frame.limit_ms = 0.0),
            ("cpu_main.limit_ms", |b| b.cpu_main.limit_ms = -1.0),
            ("duplicate", |b| {
                let first = b.gpu[0].clone();
                b.gpu.push(first);
            }),
            ("must be a-z", |b| b.gpu[0].name = "Shadows!".into()),
            ("no empty pass names", |b| b.gpu[0].passes.push(String::new())),
            ("gpu_headroom_ms", |b| b.gpu_headroom_ms = -0.5),
            ("exclusive", |b| {
                b.gpu[0].ablate = Some(ContentGroup::Terrain);
                b.gpu[0].passes = vec!["shadow".into()];
            }),
        ];
        for (reason, case) in cases {
            let mut budget = base.clone();
            case(&mut budget);
            match budget.validate() {
                Err(PerfBudgetErrorKind::BadValue(text)) => {
                    assert!(text.contains(reason), "{text:?} should mention {reason:?}");
                }
                other => panic!("{reason}: expected BadValue, got {other:?}"),
            }
        }
    }
}
