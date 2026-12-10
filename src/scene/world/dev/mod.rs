//! `--features dev` only: terrain and sky test scene, driven by environment variables (same
//! pattern as `logic/frontend/dev.rs`). Compiled out of normal builds.
//!
//! - `SENTINEL_TERRAIN_TEST=1`: "Entering the world" goes to the test region (`test_region`, its
//!   `assets/Regions/TestRegion/terrain/heightmap.r16`; run `cargo run -p terrain_bake -- generate-test` first)
//!   through the normal region path (a `ResumeRegion` at the catalog entry point): the region presentation
//!   spawns its terrain and sky, and the game camera gets `SkyCamera` (`scene/camera/spawn.rs`).
//!   Also adds `RenderDiagnosticsPlugin` + frame-time diagnostics and logs a one-line
//!   summary (frame time, slowest GPU passes) every [`PERF_LOG_SECS`] seconds.
//! - `SENTINEL_TIME_OF_DAY=<0..24>`: freezes the time of day the sky shows (`TimeOfDayOverride`): the real
//!   sun path at the region's latitude at that hour; it wins over the world clock (which keeps running) for
//!   the sun, the moon and solar output; weather still drives fog and dimming (`logic/time_weather/sky.rs`).
//! - `SENTINEL_TIME_SCALE=<x>`: the world clock runs `x` times faster (`ClockRate`; weather, respawns and
//!   refining jobs follow it).
//! - `SENTINEL_UNLOCK_ALL=1`: on the first region arrival, sends the `RegionUnlockRequested` cheat for every
//!   catalog region (handled by `logic/world/unlocks.rs`, dev builds only).
//! - `SENTINEL_SCREENSHOT=<file.png>` (+ `SENTINEL_SCREENSHOT_SECS=<s>`, default 4): one window capture `s` real
//!   seconds after the first region arrival, once the region ground is built (or after 3 x `s` at the latest).
//!   For runtime checks without touching the game window.
//! - `SENTINEL_TERRAIN_SSE=<px>[,<quantile>]`: overrides `terrain.ron` `screen_error` (pixel target and the
//!   error quantile, e.g. `2,0.95`) for terrain built after start-up, to compare LOD rules in captures.
//! - `SENTINEL_GRASS_BLADE=<r,g,b,r,g,b,occlusion>`: overrides `foliage.ron` `blade` (root, tip, root occlusion)
//!   for grass spawned after start-up, to compare colours in captures.
//! - `SENTINEL_INSPECTION_SPOT=<n>`: now an alias of `SENTINEL_CAMERA_SPOT=<n>`: the camera's `Fixed`
//!   mode at spot `n` of `camera.ron` `spots` (`logic/camera/dev.rs`).

use std::time::Duration;

use bevy::diagnostic::{Diagnostic, DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};

use crate::events::messages::world::{RegionEntered, RegionUnlockRequested};
use crate::logic::time_weather::ClockRate;
use crate::logic::time_weather::sky::TimeOfDayOverride;
use crate::logic::world::current::ResumeRegion;
use crate::sdk::foliage::grass::{BladeColors, FoliageTuning};
use crate::sdk::schedule::AppState;
use crate::sdk::terrain::config::TerrainTuning;
use crate::sdk::terrain::desc::TerrainReady;
use crate::sdk::world::{RegionCatalog, RegionGround, RegionId};

const TERRAIN_TEST: &str = "SENTINEL_TERRAIN_TEST";
const TIME_OF_DAY: &str = "SENTINEL_TIME_OF_DAY";
const TERRAIN_SSE: &str = "SENTINEL_TERRAIN_SSE";
const GRASS_BLADE: &str = "SENTINEL_GRASS_BLADE";
const TIME_SCALE: &str = "SENTINEL_TIME_SCALE";
const UNLOCK_ALL: &str = "SENTINEL_UNLOCK_ALL";
const SCREENSHOT: &str = "SENTINEL_SCREENSHOT";
const SCREENSHOT_SECS: &str = "SENTINEL_SCREENSHOT_SECS";
/// Default delay of the capture after the first arrival (real seconds).
const DEFAULT_SCREENSHOT_SECS: f32 = 4.0;
/// The capture waits for the ground at most this many times its delay.
const SCREENSHOT_GROUND_WAIT_FACTOR: f32 = 3.0;

/// The engineering test region's id (`assets/config/regions.ron`).
const TEST_REGION: &str = "test_region";
/// Seconds between performance log lines.
pub const PERF_LOG_SECS: f32 = 2.0;
/// GPU passes listed per log line.
const PERF_TOP_PASSES: usize = 8;

fn env_flag(name: &str) -> bool {
    std::env::var(name).is_ok_and(|value| value.trim() == "1")
}

fn env_number<T: std::str::FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok().and_then(|value| value.trim().parse().ok())
}

pub(super) fn plugin(app: &mut App) {
    if let Some(text) = std::env::var(TERRAIN_SSE).ok().filter(|text| !text.trim().is_empty()) {
        let numbers: Vec<f32> = text.split(',').filter_map(|part| part.trim().parse().ok()).collect();
        app.add_systems(Startup, move |tuning: Option<ResMut<TerrainTuning>>| {
            let Some(mut tuning) = tuning else { return };
            let Some(sse) = tuning.screen_error.as_mut() else { return };
            if let Some(px) = numbers.first().copied().filter(|px| px.is_finite() && *px > 0.0) {
                sse.max_error_px = px;
            }
            if let Some(q) = numbers.get(1).copied().filter(|q| (0.5..=1.0).contains(q)) {
                sse.error_quantile = q;
            }
            info!("dev terrain: screen error {} px at quantile {}", sse.max_error_px, sse.error_quantile);
        });
    }
    if let Ok(text) = std::env::var(GRASS_BLADE) {
        let n: Vec<f32> = text.split(',').filter_map(|part| part.trim().parse().ok()).collect();
        if let [r0, g0, b0, r1, g1, b1, occlusion] = n.as_slice() {
            let blade = BladeColors { root: [*r0, *g0, *b0], tip: [*r1, *g1, *b1], root_occlusion: *occlusion };
            app.add_systems(Startup, move |tuning: Option<ResMut<FoliageTuning>>| {
                let Some(mut tuning) = tuning else { return };
                tuning.blade = Some(blade);
                info!("dev grass: blade colours {blade:?}");
            });
        }
    }
    if let Some(hours) = env_number::<f32>(TIME_OF_DAY).filter(|h| h.is_finite()) {
        info!("dev sky: time of day frozen at {hours} h");
        app.insert_resource(TimeOfDayOverride { hours });
    }
    if let Some(scale) = env_number::<f64>(TIME_SCALE).filter(|x| x.is_finite() && *x >= 0.0) {
        info!("dev clock: {scale} x game time");
        app.insert_resource(ClockRate(scale));
    }
    if env_flag(UNLOCK_ALL) {
        info!("dev world: every region unlocks on the first arrival");
        app.add_systems(Update, unlock_all_regions.run_if(in_state(AppState::InGame)));
    }
    if let Some(path) = std::env::var_os(SCREENSHOT).filter(|path| !path.is_empty()) {
        let after = env_number::<f32>(SCREENSHOT_SECS)
            .filter(|secs| secs.is_finite() && *secs >= 0.0)
            .unwrap_or(DEFAULT_SCREENSHOT_SECS);
        info!("dev capture: {} after {after} s", path.display());
        app.insert_resource(DevCapture { path: path.into(), after, since_arrival: None, taken: false })
            .add_systems(Update, capture_window.run_if(in_state(AppState::InGame)));
    }
    if !env_flag(TERRAIN_TEST) {
        return;
    }
    info!("dev terrain test: on");
    if !app.is_plugin_added::<FrameTimeDiagnosticsPlugin>() {
        app.add_plugins(FrameTimeDiagnosticsPlugin::default());
    }
    app.add_plugins(RenderDiagnosticsPlugin)
        .add_systems(Startup, resume_in_test_region)
        .add_systems(Update, log_performance.run_if(in_state(AppState::InGame)));
}

/// `Startup`: the first "Entering the world" arrives in the test region at its entry point.
fn resume_in_test_region(mut commands: Commands, catalog: Option<Res<RegionCatalog>>) {
    let Some(entry) = RegionId::new(TEST_REGION)
        .ok()
        .and_then(|region| catalog.as_deref().and_then(|catalog| catalog.region(&region)).cloned())
    else {
        error!("dev terrain test: region {TEST_REGION} is not in the catalog");
        return;
    };
    commands.insert_resource(ResumeRegion { region: entry.id, point: entry.entry_point });
}

/// On the first region arrival: the unlock cheat for every catalog region (once per run).
fn unlock_all_regions(
    mut entered: MessageReader<RegionEntered>,
    catalog: Option<Res<RegionCatalog>>,
    mut done: Local<bool>,
    mut unlock: MessageWriter<RegionUnlockRequested>,
) {
    if *done || entered.read().count() == 0 {
        return;
    }
    *done = true;
    for entry in catalog.iter().flat_map(|catalog| catalog.regions.iter()) {
        unlock.write(RegionUnlockRequested { region: entry.id.clone() });
    }
}

/// The planned window capture.
#[derive(Resource, Debug)]
struct DevCapture {
    path: std::path::PathBuf,
    after: f32,
    since_arrival: Option<f32>,
    taken: bool,
}

/// Takes the one capture (see the module doc).
fn capture_window(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut entered: MessageReader<RegionEntered>,
    grounds: Query<(), (With<RegionGround>, With<TerrainReady>)>,
    mut capture: ResMut<DevCapture>,
) {
    if entered.read().count() > 0 && capture.since_arrival.is_none() {
        capture.since_arrival = Some(0.0);
    }
    let Some(since) = capture.since_arrival.map(|since| since + time.delta_secs()) else {
        return;
    };
    capture.since_arrival = Some(since);
    let ground_ready = !grounds.is_empty();
    let due = since >= capture.after && (ground_ready || since >= capture.after * SCREENSHOT_GROUND_WAIT_FACTOR);
    if capture.taken || !due {
        return;
    }
    capture.taken = true;
    info!("dev capture: taking {} ({since:.1} s after arrival, ground ready: {ground_ready})", capture.path.display());
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(capture.path.clone()));
}

fn log_performance(time: Res<Time<Real>>, store: Res<DiagnosticsStore>, mut since: Local<Duration>) {
    *since += time.delta();
    if since.as_secs_f32() < PERF_LOG_SECS {
        return;
    }
    *since = Duration::ZERO;
    let frame_ms = store.get(&FrameTimeDiagnosticsPlugin::FRAME_TIME).and_then(Diagnostic::smoothed);
    let fps = store.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(Diagnostic::smoothed);
    let mut passes: Vec<(String, f64)> = store
        .iter()
        .filter_map(|diagnostic| {
            let path = diagnostic.path().as_str();
            let pass = path.strip_prefix("render/")?.strip_suffix("/elapsed_gpu")?;
            diagnostic.smoothed().map(|ms| (pass.to_owned(), ms))
        })
        .collect();
    passes.sort_by(|a, b| b.1.total_cmp(&a.1));
    let gpu_total: f64 = passes.iter().filter(|(pass, _)| !pass.contains('/')).map(|(_, ms)| ms).sum();
    let top: Vec<String> = passes.iter().take(PERF_TOP_PASSES).map(|(pass, ms)| format!("{pass} {ms:.2}")).collect();
    info!(
        "dev perf: frame {:.2} ms ({:.1} fps) | gpu top-level sum {gpu_total:.2} ms | {}",
        frame_ms.unwrap_or(f64::NAN),
        fps.unwrap_or(f64::NAN),
        top.join(", ")
    );
}
