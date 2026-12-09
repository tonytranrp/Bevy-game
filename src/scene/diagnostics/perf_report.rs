//! The perf harness's report: one budget line (PASS / FAIL / N/A) per item and spot, the log, `perf.csv`
//! and `summary.ron` under `<target>/perf/<unix seconds>/`.

use std::fmt::Write as _;
use std::path::PathBuf;

use bevy::prelude::*;

use super::perf::{PerfRun, SpotResult};
use crate::sdk::assets::perf_budget::PerfBudget;
use crate::utils::diagnostics::budget::{BudgetLine, Verdict};
use crate::utils::diagnostics::stats::SampleStats;
use crate::utils::math::cast::u32_to_f32;

/// Every budget line of every spot.
pub(super) fn budget_lines(results: &[SpotResult], budget: &PerfBudget) -> Vec<BudgetLine> {
    let mut lines = Vec::new();
    for result in results {
        let spot = format!("spot {}", result.spot);
        let mut push = |name: &str, stats: Option<&SampleStats>, statistic, limit: f32| {
            lines.push(BudgetLine {
                name: name.to_owned(),
                spot: spot.clone(),
                statistic,
                limit: f64::from(limit),
                verdict: Verdict::judge(stats, statistic, f64::from(limit)),
            });
        };
        push("frame", result.frame.as_ref(), budget.frame.statistic.statistic(), budget.frame.limit_ms);
        push("cpu_main", result.cpu.as_ref(), budget.cpu_main.statistic.statistic(), budget.cpu_main.limit_ms);
        push("gpu_total", result.gpu_total.as_ref(), budget.gpu_total.statistic.statistic(), budget.gpu_total.limit_ms);
        for (item, stats) in budget.gpu.iter().zip(&result.gpu_items) {
            push(&format!("gpu.{}", item.name), stats.as_ref(), budget.gpu_total.statistic.statistic(), item.limit_ms);
        }
    }
    lines
}

/// Logs the verdicts and writes `perf.csv` and `summary.ron`.
pub(super) fn report(run: &PerfRun, budget: &PerfBudget) {
    let lines = budget_lines(&run.results, budget);
    for line in &lines {
        if line.verdict.is_fail() {
            warn!("perf: {line}");
        } else {
            info!("perf: {line}");
        }
    }
    let failed = lines.iter().filter(|line| line.verdict.is_fail()).count();
    let not_measured = lines.iter().filter(|line| line.verdict == Verdict::NotMeasured).count();
    info!(
        "perf: {} lines, {failed} FAIL, {not_measured} N/A (GPU split + headroom = {:.1} ms)",
        lines.len(),
        budget.gpu_split_total_ms()
    );

    let dir = output_dir();
    if let Err(error) = std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::write(dir.join("perf.csv"), &run.csv))
        .and_then(|()| std::fs::write(dir.join("summary.ron"), summary_ron(&run.results, &lines, budget)))
    {
        error!("perf harness: cannot write {}: {error}", dir.display());
    } else {
        info!("perf harness: wrote {}", dir.display());
    }
}

/// `<target>/perf/<unix seconds>`: `CARGO_TARGET_DIR` when set (shared build folder), else
/// `target/` of the crate.
fn output_dir() -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target"), PathBuf::from);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs());
    target.join("perf").join(stamp.to_string())
}

fn stats_ron(stats: Option<&SampleStats>) -> String {
    stats.map_or_else(
        || "None".to_owned(),
        |s| {
            format!(
                "Some((count: {}, mean: {:.3}, p50: {:.3}, p95: {:.3}, p99: {:.3}, max: {:.3}))",
                s.count, s.mean, s.p50, s.p95, s.p99, s.max
            )
        },
    )
}

/// The summary as RON text (written by hand: `scene` does not use serde).
fn summary_ron(results: &[SpotResult], lines: &[BudgetLine], budget: &PerfBudget) -> String {
    let mut out = String::from("(\n    spots: [\n");
    for result in results {
        let _ = writeln!(
            out,
            "        (spot: {:?}, name: {:?}, entities: {:.0}, meshes: {}, frame_ms: {}, cpu_main_ms: {}, gpu_total_ms: {}, gpu_items_ms: [{}]),",
            result.spot,
            result.name,
            result.entities,
            result.meshes,
            stats_ron(result.frame.as_ref()),
            stats_ron(result.cpu.as_ref()),
            stats_ron(result.gpu_total.as_ref()),
            budget
                .gpu
                .iter()
                .zip(&result.gpu_items)
                .map(|(item, stats)| format!("({:?}, {})", item.name, stats_ron(stats.as_ref())))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    out.push_str("    ],\n    verdicts: [\n");
    for line in lines {
        let _ = writeln!(out, "        {:?},", line.to_string());
    }
    let _ = write!(
        out,
        "    ],\n    warmup_frames: {},\n    sample_frames: {},\n    seconds_per_spot_at_60fps: {:.1},\n)\n",
        budget.warmup_frames,
        budget.sample_frames,
        u32_to_f32(budget.warmup_frames + budget.sample_frames) / 60.0
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk::assets::embedded::EmbeddedConfig;
    use crate::utils::diagnostics::stats::stats;

    fn budget() -> PerfBudget {
        PerfBudget::parse_config(PerfBudget::config_text()).expect("embedded budget")
    }

    fn result(frame_ms: &[f64], gpu: Option<&[f64]>) -> SpotResult {
        let budget = budget();
        SpotResult {
            spot: "0".to_owned(),
            name: "valley".into(),
            entities: 1234.0,
            meshes: 56,
            frame: stats(frame_ms),
            cpu: stats(&[2.0, 3.0]),
            gpu_total: gpu.and_then(stats),
            gpu_items: budget
                .gpu
                .iter()
                .map(|item| if item.passes.is_empty() { None } else { gpu.and_then(stats) })
                .collect(),
        }
    }

    #[test]
    fn budget_lines_judge_every_item_and_mark_missing_gpu_as_not_measured() {
        let budget = budget();
        let lines = budget_lines(&[result(&[10.0, 12.0, 30.0], None)], &budget);
        assert_eq!(lines.len(), 3 + budget.gpu.len(), "frame, cpu, gpu total and each GPU item");
        let by_name = |name: &str| lines.iter().find(|line| line.name == name).map(|line| line.verdict);
        assert!(matches!(by_name("frame"), Some(Verdict::Fail { .. })), "p95 of 10/12/30 ms exceeds 16.6 ms");
        assert!(matches!(by_name("cpu_main"), Some(Verdict::Pass { .. })));
        assert_eq!(by_name("gpu_total"), Some(Verdict::NotMeasured), "no GPU timings: never a pass");
        assert_eq!(by_name("gpu.terrain"), Some(Verdict::NotMeasured));
    }

    #[test]
    fn summary_is_ron_with_every_spot_and_verdict() {
        let budget = budget();
        let results = [result(&[8.0, 9.0], Some(&[5.0, 6.0]))];
        let lines = budget_lines(&results, &budget);
        let text = summary_ron(&results, &lines, &budget);
        assert!(text.starts_with("(\n    spots: ["));
        assert!(text.contains("name: \"valley\""));
        assert!(text.contains("frame_ms: Some((count: 2"));
        assert!(text.contains("(\"shadows\", Some((count: 2"), "measured GPU item: {text}");
        assert!(text.contains("(\"terrain\", None)"), "item without passes: {text}");
        assert!(text.contains("gpu.shadows @ spot 0"), "verdict line: {text}");
        assert_eq!(
            text.matches("PASS").count() + text.matches("FAIL").count() + text.matches("N/A").count(),
            lines.len()
        );
        assert_eq!(text.matches('(').count(), text.matches(')').count(), "balanced");
    }

    #[test]
    fn output_goes_under_target_perf() {
        let dir = output_dir();
        let parent = dir.parent().expect("perf folder");
        assert!(parent.ends_with("perf"), "{}", dir.display());
    }
}
