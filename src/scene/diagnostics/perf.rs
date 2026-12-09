//! `--features dev`, `SENTINEL_PERF_RUN=1`: the performance harness. Once in the game with the
//! terrain ready (or after the budget's timeout), it visits each camera spot of the budget with
//! the fixed-spot camera (`CameraModeRequested`), waits the warm-up frames, samples frame time,
//! main-thread CPU time and GPU pass times (`RenderDiagnosticsPlugin`, when the backend has GPU
//! timestamps), then logs one PASS / FAIL / N/A line per budget item, writes a CSV of every
//! sampled frame and a RON summary to `<target>/perf/<unix seconds>/`, and exits.
//!
//! Content drawn inside the shared passes (terrain, the player body) is measured by ablation: after the
//! full sample at a spot, each budget item with `ablate` hides its content (`perf_ablation.rs`), waits
//! `ablation_warmup_frames`, samples the GPU total again and shows it again; the item's cost is
//! `with - without` (`ablation_cost`). Report and files: `perf_report.rs`.
//!
//! Use with `SENTINEL_TERRAIN_TEST=1` and the auto-continue variables, e.g.
//! `SENTINEL_AUTO_CONTINUE_SECS=1 SENTINEL_AUTO_READY_SECS=1 SENTINEL_TERRAIN_TEST=1
//! SENTINEL_PERF_RUN=1 cargo run --release --features dev`.
//!
//! Main-thread CPU time = wall time from the first system of `First` to the last of `Last` in one
//! main-world update (render-world work runs in parallel and is not included).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::Instant;

use bevy::diagnostic::{DiagnosticsStore, EntityCountDiagnosticsPlugin, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;

use super::perf_ablation::{Content, Hidden, hide, restore};
use super::perf_report::report;
use crate::events::messages::app::ResumeRequested;
use crate::events::messages::camera::CameraModeRequested;
use crate::sdk::assets::perf_budget::{PerfBudget, PerfBudgetError};
use crate::sdk::camera::{CameraModeKind, CameraTuning};
use crate::sdk::schedule::{AppState, GameState};
use crate::sdk::terrain::TerrainFailed;
use crate::sdk::terrain::desc::TerrainReady;
use crate::utils::diagnostics::budget::sum_matching_spans;
use crate::utils::diagnostics::stats::{SampleStats, ablation_cost, stats};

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
    /// Budget item `item`'s content hidden at spot `index`: `frames` into its warm-up, then its samples.
    AblateWarmup {
        index: usize,
        item: usize,
        frames: u32,
    },
    AblateSample {
        index: usize,
        item: usize,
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
    /// GPU totals with each item's ablated content hidden (empty for items without `ablate`).
    ablated: Vec<Vec<f64>>,
}

/// Results of one spot.
#[derive(Debug)]
pub(super) struct SpotResult {
    /// Fixed spot number or `orbit`.
    pub(super) spot: String,
    pub(super) name: String,
    pub(super) entities: f64,
    pub(super) meshes: usize,
    pub(super) frame: Option<SampleStats>,
    pub(super) cpu: Option<SampleStats>,
    pub(super) gpu_total: Option<SampleStats>,
    pub(super) gpu_items: Vec<Option<SampleStats>>,
}

/// The harness state (present only when `SENTINEL_PERF_RUN=1`).
#[derive(Resource, Debug)]
pub(super) struct PerfRun {
    phase: Phase,
    samples: SpotSamples,
    pub(super) results: Vec<SpotResult>,
    pub(super) csv: String,
    /// Time of the last GPU measurement used, per diagnostic path (each is counted once).
    seen_gpu: HashMap<String, Instant>,
    /// Content hidden by the running ablation (restored after it).
    hidden: Vec<Hidden>,
    /// A spot whose samples are complete (finished by `drive_run`).
    done_spot: Option<usize>,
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
        hidden: Vec::new(),
        done_spot: None,
    });
}

/// The harness state machine (one step per frame).
fn drive_run(
    mut commands: Commands,
    content: Content,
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
                run.samples = SpotSamples {
                    gpu_items: vec![Vec::new(); budget.gpu.len()],
                    ablated: vec![Vec::new(); budget.gpu.len()],
                    ..default()
                };
                mark_gpu_seen(&mut run, &store);
                Phase::Sample { index, frames: 0 }
            } else {
                Phase::Warmup { index, frames: frames + 1 }
            };
        }
        Phase::Sample { index, frames } => {
            sample_frame(&mut run, &budget, &store, &clock, index, frames);
            if frames + 1 >= budget.sample_frames {
                next_ablation(&mut commands, &content, &mut run, &budget, index, 0);
            } else {
                run.phase = Phase::Sample { index, frames: frames + 1 };
            }
        }
        Phase::AblateWarmup { index, item, frames } => {
            run.phase = if frames + 1 >= budget.ablation_warmup_frames {
                mark_gpu_seen(&mut run, &store);
                Phase::AblateSample { index, item, frames: 0 }
            } else {
                Phase::AblateWarmup { index, item, frames: frames + 1 }
            };
        }
        Phase::AblateSample { index, item, frames } => {
            let gpu = fresh_gpu_spans(&mut run, &store);
            if let (Some(ms), Some(series)) = (
                sum_matching_spans(gpu.iter().map(|(span, ms)| (span.as_str(), *ms)), &[]),
                run.samples.ablated.get_mut(item),
            ) {
                series.push(ms);
            }
            if frames + 1 >= budget.sample_frames {
                restore(&mut commands, std::mem::take(&mut run.hidden));
                next_ablation(&mut commands, &content, &mut run, &budget, index, item + 1);
            } else {
                run.phase = Phase::AblateSample { index, item, frames: frames + 1 };
            }
        }
        Phase::Finished => {}
    }
    // `next_ablation` marks a spot as done once its last ablation (or the full sample) is over.
    if let Some(done) = run.done_spot.take() {
        finish_spot(&mut run, &budget, &camera, &store, &meshes, done);
        if done + 1 < budget.visit_count() {
            go_to_spot(&mut run, &budget, &camera, done + 1, &mut modes);
        } else {
            report(&run, &budget);
            run.phase = Phase::Finished;
            exit.write(AppExit::Success);
        }
    }
}

/// Starts the next ablation of spot `index` from budget item `from` (hides its content), or marks the spot
/// done when no item is left.
fn next_ablation(
    commands: &mut Commands,
    content: &Content,
    run: &mut PerfRun,
    budget: &PerfBudget,
    index: usize,
    from: usize,
) {
    for (item, gpu_item) in budget.gpu.iter().enumerate().skip(from) {
        let Some(group) = gpu_item.ablate else { continue };
        let hidden = hide(commands, content, group);
        if hidden.is_empty() {
            info!("perf harness: nothing to hide for gpu.{} ({group:?}), not measured", gpu_item.name);
            continue;
        }
        info!("perf harness: gpu.{}: {} {group:?} entities hidden", gpu_item.name, hidden.len());
        run.hidden = hidden;
        run.phase = Phase::AblateWarmup { index, item, frames: 0 };
        return;
    }
    run.done_spot = Some(index);
}

fn go_to_spot(
    run: &mut PerfRun,
    budget: &PerfBudget,
    camera: &CameraTuning,
    index: usize,
    modes: &mut MessageWriter<CameraModeRequested>,
) {
    if index >= budget.visit_count() {
        return;
    }
    let (label, name) = spot_label(budget, camera, index);
    info!("perf harness: spot {label} \"{name}\" (warm-up {} frames)", budget.warmup_frames);
    let request = match budget.fixed_spot(index) {
        Some(spot) => CameraModeRequested { mode: CameraModeKind::Fixed, spot: Some(spot) },
        None => CameraModeRequested { mode: CameraModeKind::ThirdPersonOrbit, spot: None },
    };
    modes.write(request);
    run.phase = Phase::Warmup { index, frames: 0 };
}

/// `(label, name)` of visit `index`: a fixed spot's number and name, or the orbit camera.
fn spot_label(budget: &PerfBudget, camera: &CameraTuning, index: usize) -> (String, String) {
    match budget.fixed_spot(index) {
        Some(spot) => (spot.to_string(), camera.spots.get(spot).map_or_else(|| "?".to_owned(), |s| s.name.clone())),
        None => ("orbit".to_owned(), "gameplay orbit camera behind the player".to_owned()),
    }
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
    let spot = budget.fixed_spot(index).map_or_else(|| "orbit".to_owned(), |spot| spot.to_string());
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
    let (spot, name) = spot_label(budget, camera, index);
    let entities = store
        .get(&EntityCountDiagnosticsPlugin::ENTITY_COUNT)
        .and_then(bevy::diagnostic::Diagnostic::value)
        .unwrap_or(0.0);
    let samples = std::mem::take(&mut run.samples);
    let full = stats(&samples.gpu_total);
    run.results.push(SpotResult {
        spot,
        name,
        entities,
        meshes: meshes.len(),
        frame: stats(&samples.frame),
        cpu: stats(&samples.cpu),
        gpu_total: full,
        gpu_items: budget
            .gpu
            .iter()
            .zip(&samples.gpu_items)
            .zip(&samples.ablated)
            .map(|((item, series), ablated)| match item.ablate {
                Some(_) => full.as_ref().zip(stats(ablated)).map(|(with, without)| ablation_cost(with, &without)),
                None => stats(series),
            })
            .collect(),
    });
}
