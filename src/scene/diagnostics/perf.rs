//! `--features dev`, `SENTINEL_PERF_RUN=1`: the performance harness. Once in the game with the
//! terrain ready (or after the budget's timeout), it visits each camera spot of the budget with
//! the fixed-spot camera (`CameraModeRequested`), waits the warm-up frames, samples frame time,
//! main-thread CPU time and GPU pass times (`RenderDiagnosticsPlugin`, when the backend has GPU
//! timestamps), then logs one PASS / FAIL / N/A line per budget item, writes a CSV of every
//! sampled frame and a RON summary to `<target>/perf/<unix seconds>/`, and exits.
//!
//! Use with `SENTINEL_TERRAIN_TEST=1` and the auto-continue variables, e.g.
//! `SENTINEL_AUTO_CONTINUE_SECS=1 SENTINEL_AUTO_READY_SECS=1 SENTINEL_TERRAIN_TEST=1
//! SENTINEL_PERF_RUN=1 cargo run --release --features dev`.
//!
//! Main-thread CPU time = wall time from the first system of `First` to the last of `Last` in one
//! main-world update (render-world work runs in parallel and is not included).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Instant;

use bevy::diagnostic::{DiagnosticsStore, EntityCountDiagnosticsPlugin, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;

use crate::events::messages::app::ResumeRequested;
use crate::events::messages::camera::CameraModeRequested;
use crate::sdk::assets::perf_budget::{PerfBudget, PerfBudgetError};
use crate::sdk::camera::{CameraModeKind, CameraTuning};
use crate::sdk::schedule::{AppState, GameState};
use crate::sdk::terrain::TerrainFailed;
use crate::sdk::terrain::desc::TerrainReady;
use crate::utils::diagnostics::budget::{BudgetLine, Verdict, sum_matching_spans};
use crate::utils::diagnostics::stats::{SampleStats, stats};
use crate::utils::math::cast::u32_to_f32;

const PERF_RUN: &str = "SENTINEL_PERF_RUN";

/// Where the harness is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Waiting for `TerrainReady` (since this real time).
    WaitTerrain {
        since_secs: f32,
    },
    /// At spot `index` of the budget's list, `frames` frames in.
    Warmup {
        index: usize,
        frames: u32,
    },
    Sample {
        index: usize,
        frames: u32,
    },
    Finished,
}

/// Samples of one spot.
#[derive(Debug, Default)]
/// Samples of one spot, all in milliseconds.
struct SpotSamples {
    frame: Vec<f64>,
    cpu: Vec<f64>,
    gpu_total: Vec<f64>,
    /// One series per budget GPU item.
    gpu_items: Vec<Vec<f64>>,
}

/// Results of one spot.
#[derive(Debug)]
struct SpotResult {
    spot: usize,
    name: String,
    entities: f64,
    meshes: usize,
    frame: Option<SampleStats>,
    cpu: Option<SampleStats>,
    gpu_total: Option<SampleStats>,
    gpu_items: Vec<Option<SampleStats>>,
}

/// The harness state (present only when `SENTINEL_PERF_RUN=1`).
#[derive(Resource, Debug)]
struct PerfRun {
    phase: Phase,
    samples: SpotSamples,
    results: Vec<SpotResult>,
    csv: String,
    /// Time of the last GPU measurement used, per diagnostic path (each is counted once).
    seen_gpu: HashMap<String, Instant>,
}

/// Main-thread time of the last complete update.
#[derive(Resource, Debug, Default)]
struct MainThreadClock {
    started: Option<Instant>,
    last_ms: Option<f64>,
}

/// Adds the harness when `SENTINEL_PERF_RUN=1` (and the diagnostics plugins it reads).
pub fn plugin(app: &mut App) {
    if !std::env::var(PERF_RUN).is_ok_and(|value| value.trim() == "1") {
        return;
    }
    info!("perf harness: on");
    if !app.is_plugin_added::<FrameTimeDiagnosticsPlugin>() {
        app.add_plugins(FrameTimeDiagnosticsPlugin::default());
    }
    if !app.is_plugin_added::<RenderDiagnosticsPlugin>() {
        app.add_plugins(RenderDiagnosticsPlugin);
    }
    if !app.is_plugin_added::<EntityCountDiagnosticsPlugin>() {
        app.add_plugins(EntityCountDiagnosticsPlugin::default());
    }
    app.init_resource::<MainThreadClock>()
        .add_systems(First, start_main_clock)
        .add_systems(Last, stop_main_clock)
        .add_systems(OnEnter(AppState::InGame), begin_run)
        .add_systems(Update, drive_run.run_if(in_state(AppState::InGame).and_then(resource_exists::<PerfRun>)));
}

fn start_main_clock(mut clock: ResMut<MainThreadClock>) {
    clock.started = Some(Instant::now());
}

fn stop_main_clock(mut clock: ResMut<MainThreadClock>) {
    if let Some(started) = clock.started.take() {
        clock.last_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
    }
}

fn begin_run(
    mut commands: Commands,
    time: Res<Time<Real>>,
    budget: Option<Res<PerfBudget>>,
    error: Option<Res<PerfBudgetError>>,
    running: Option<Res<PerfRun>>,
) {
    if running.is_some() {
        // Re-entering the game (region travel) keeps the run going.
        return;
    }
    if budget.is_none() {
        error!("perf harness: no valid budget ({:?}); not running", error.map(|error| error.0.clone()));
        return;
    }
    commands.insert_resource(PerfRun {
        phase: Phase::WaitTerrain { since_secs: time.elapsed_secs() },
        samples: SpotSamples::default(),
        results: Vec::new(),
        csv: String::from("spot,frame,frame_ms,cpu_main_ms,gpu_total_ms\n"),
        seen_gpu: HashMap::new(),
    });
}

/// The harness state machine (one step per frame).
fn drive_run(
    time: Res<Time<Real>>,
    budget: Option<Res<PerfBudget>>,
    camera: Res<CameraTuning>,
    game_state: Option<Res<State<GameState>>>,
    terrain: Query<(Has<TerrainReady>, Option<&TerrainFailed>)>,
    store: Res<DiagnosticsStore>,
    clock: Res<MainThreadClock>,
    meshes: Res<Assets<Mesh>>,
    mut run: ResMut<PerfRun>,
    mut modes: MessageWriter<CameraModeRequested>,
    mut resume: MessageWriter<ResumeRequested>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(budget) = budget else { return };
    if game_state.is_some_and(|state| *state.get() == GameState::Paused) {
        // Focus loss pauses the game; the harness needs the camera running.
        resume.write(ResumeRequested);
        return;
    }
    match run.phase {
        Phase::WaitTerrain { since_secs } => {
            let ready = terrain.iter().any(|(ready, _)| ready);
            if let Some(failed) = terrain.iter().find_map(|(_, failed)| failed) {
                warn!("perf harness: terrain failed ({}), measuring anyway", failed.0);
            }
            let waited = time.elapsed_secs() - since_secs;
            if ready || waited >= budget.terrain_timeout_secs {
                if !ready {
                    warn!("perf harness: terrain not ready after {waited:.0} s, measuring anyway");
                }
                go_to_spot(&mut run, &budget, &camera, 0, &mut modes);
            }
        }
        Phase::Warmup { index, frames } => {
            run.phase = if frames + 1 >= budget.warmup_frames {
                run.samples = SpotSamples { gpu_items: vec![Vec::new(); budget.gpu.len()], ..default() };
                mark_gpu_seen(&mut run, &store);
                Phase::Sample { index, frames: 0 }
            } else {
                Phase::Warmup { index, frames: frames + 1 }
            };
        }
        Phase::Sample { index, frames } => {
            sample_frame(&mut run, &budget, &store, &clock, index, frames);
            if frames + 1 >= budget.sample_frames {
                finish_spot(&mut run, &budget, &camera, &store, &meshes, index);
                if index + 1 < budget.spots.len() {
                    go_to_spot(&mut run, &budget, &camera, index + 1, &mut modes);
                } else {
                    report(&run, &budget);
                    run.phase = Phase::Finished;
                    exit.write(AppExit::Success);
                }
            } else {
                run.phase = Phase::Sample { index, frames: frames + 1 };
            }
        }
        Phase::Finished => {}
    }
}

fn go_to_spot(
    run: &mut PerfRun,
    budget: &PerfBudget,
    camera: &CameraTuning,
    index: usize,
    modes: &mut MessageWriter<CameraModeRequested>,
) {
    let Some(&spot) = budget.spots.get(index) else { return };
    let name = camera.spots.get(spot).map_or("?", |spot| spot.name.as_str());
    info!("perf harness: spot {spot} \"{name}\" (warm-up {} frames)", budget.warmup_frames);
    modes.write(CameraModeRequested { mode: CameraModeKind::Fixed, spot: Some(spot) });
    run.phase = Phase::Warmup { index, frames: 0 };
}

/// GPU pass times measured since the last call: `(span path, ms)` of every `render/<span>/elapsed_gpu`
/// diagnostic, summing every new measurement of a path. A pass recorded several times in one frame
/// (one span per shadow cascade or per view, same path) adds one measurement each; reading only the
/// latest would count just one of them.
fn fresh_gpu_spans(run: &mut PerfRun, store: &DiagnosticsStore) -> Vec<(String, f64)> {
    let mut fresh = Vec::new();
    for diagnostic in store.iter() {
        let path = diagnostic.path().as_str();
        let Some(span) = path.strip_prefix("render/").and_then(|rest| rest.strip_suffix("/elapsed_gpu")) else {
            continue;
        };
        let seen = run.seen_gpu.get(path).copied();
        let new: Vec<_> = diagnostic.measurements().filter(|m| seen.is_none_or(|seen| m.time > seen)).collect();
        let Some(latest) = new.iter().map(|m| m.time).max() else { continue };
        run.seen_gpu.insert(path.to_owned(), latest);
        fresh.push((span.to_owned(), new.iter().map(|m| m.value).sum()));
    }
    fresh
}

fn mark_gpu_seen(run: &mut PerfRun, store: &DiagnosticsStore) {
    let _ = fresh_gpu_spans(run, store);
}

fn sample_frame(
    run: &mut PerfRun,
    budget: &PerfBudget,
    store: &DiagnosticsStore,
    clock: &MainThreadClock,
    index: usize,
    frame: u32,
) {
    let frame_ms = store
        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
        .and_then(|diagnostic| diagnostic.measurement())
        .map(|measurement| measurement.value);
    let gpu = fresh_gpu_spans(run, store);
    let spans = || gpu.iter().map(|(span, ms)| (span.as_str(), *ms));
    let gpu_total = sum_matching_spans(spans(), &[]);
    if let Some(ms) = frame_ms {
        run.samples.frame.push(ms);
    }
    if let Some(ms) = clock.last_ms {
        run.samples.cpu.push(ms);
    }
    if let Some(ms) = gpu_total {
        run.samples.gpu_total.push(ms);
        for (item, series) in budget.gpu.iter().zip(run.samples.gpu_items.iter_mut()) {
            if item.passes.is_empty() {
                continue;
            }
            // A frame with GPU timings but no matching pass costs 0 ms for this item.
            series.push(sum_matching_spans(spans(), &item.passes).unwrap_or(0.0));
        }
    }
    let spot = budget.spots.get(index).copied().unwrap_or_default();
    let cell = |value: Option<f64>| value.map_or(String::new(), |value| format!("{value:.3}"));
    let _ = writeln!(run.csv, "{spot},{frame},{},{},{}", cell(frame_ms), cell(clock.last_ms), cell(gpu_total));
}

fn finish_spot(
    run: &mut PerfRun,
    budget: &PerfBudget,
    camera: &CameraTuning,
    store: &DiagnosticsStore,
    meshes: &Assets<Mesh>,
    index: usize,
) {
    let spot = budget.spots.get(index).copied().unwrap_or_default();
    let entities = store
        .get(&EntityCountDiagnosticsPlugin::ENTITY_COUNT)
        .and_then(bevy::diagnostic::Diagnostic::value)
        .unwrap_or(0.0);
    let samples = std::mem::take(&mut run.samples);
    run.results.push(SpotResult {
        spot,
        name: camera.spots.get(spot).map_or_else(|| "?".to_owned(), |spot| spot.name.clone()),
        entities,
        meshes: meshes.len(),
        frame: stats(&samples.frame),
        cpu: stats(&samples.cpu),
        gpu_total: stats(&samples.gpu_total),
        gpu_items: samples.gpu_items.iter().map(|series| stats(series)).collect(),
    });
}

/// Every budget line of every spot.
fn budget_lines(results: &[SpotResult], budget: &PerfBudget) -> Vec<BudgetLine> {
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
fn report(run: &PerfRun, budget: &PerfBudget) {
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
            "        (spot: {}, name: {:?}, entities: {:.0}, meshes: {}, frame_ms: {}, cpu_main_ms: {}, gpu_total_ms: {}, gpu_items_ms: [{}]),",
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

    fn budget() -> PerfBudget {
        PerfBudget::parse_config(PerfBudget::config_text()).expect("embedded budget")
    }

    fn result(frame_ms: &[f64], gpu: Option<&[f64]>) -> SpotResult {
        let budget = budget();
        SpotResult {
            spot: 0,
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
