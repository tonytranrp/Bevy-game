//! Replay golden tests: recorded `RigInput` sequences (walk, sprint, orbit, zoom, teleport cut) run
//! through the real pure pipeline (`modifiers::run_rig`: mode solve + smoothing + collision + terrain)
//! on a small synthetic heightmap with a wall, and the poses are compared with
//! `tests/camera_golden/<name>.ron`. A changed pose fails with a diff; regenerate on purpose with
//! `CAMERA_GOLDEN_UPDATE=1 cargo test -p bevy_game golden`.

use std::path::PathBuf;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::config::{CAMERA_RON, CameraTuning};
use super::input::{MovementState, RigInput};
use super::modes::{CameraMode, OrbitState, ShoulderSide, ViewPrefs};
use super::modifiers::{RigState, WorldProbe, run_rig};

/// Frames between recorded poses.
const RECORD_EVERY: u32 = 10;
/// Position / rotation / FOV tolerance.
const TOLERANCE: f32 = 1e-3;
const FRAME_DT: f32 = 1.0 / 60.0;

/// One recorded pose.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct GoldenFrame {
    frame: u32,
    position: [f32; 3],
    rotation: [f32; 4],
    fov_deg: f32,
}

/// One scripted input segment.
#[derive(Debug, Clone, Copy)]
struct Segment {
    frames: u32,
    /// Walk input (x right, y forward, in the camera frame) and sprint.
    walk: Vec2,
    sprint: bool,
    /// Mouse look per frame (radians).
    look: Vec2,
    zoom: f32,
    /// Teleport the target by this much at the segment start (cut).
    teleport: Option<Vec3>,
}

impl Segment {
    const fn hold(frames: u32) -> Self {
        Self { frames, walk: Vec2::ZERO, sprint: false, look: Vec2::ZERO, zoom: 0.0, teleport: None }
    }
}

/// Synthetic rolling terrain.
fn height(xz: Vec2) -> f32 {
    1.5 * (xz.x * 0.21).sin() + 1.0 * (xz.y * 0.17).cos()
}

/// A wall: the plane x = 6 blocks sweeps crossing it (sphere centre stops `radius` before it).
fn wall_sweep(start: Vec3, end: Vec3, radius: f32) -> Option<f32> {
    let wall = 6.0;
    let delta = end - start;
    let length = delta.length();
    if length < 1e-5 || end.x < wall - radius || start.x >= wall - radius {
        return None;
    }
    let direction = delta / length;
    (direction.x > 1e-6).then(|| ((wall - radius - start.x) / direction.x).clamp(0.0, length))
}

/// Runs `segments` and records every `RECORD_EVERY`th pose.
fn replay(segments: &[Segment]) -> Vec<GoldenFrame> {
    let tuning = CameraTuning::from_ron(CAMERA_RON).expect("valid camera.ron");
    let prefs = ViewPrefs { fov_deg: tuning.fov.default_deg, smooth_look: true, auto_recenter: true };
    let mut mode = CameraMode::ThirdPersonOrbit(OrbitState::new(
        0.0,
        tuning.orbit.start_pitch_deg.to_radians(),
        tuning.orbit.distance_m.default,
        ShoulderSide::Right,
    ));
    let mut state = RigState::default();
    let ground = |xz: Vec2| Some(height(xz));
    let world = WorldProbe { ground: &ground, sweep: &wall_sweep };
    let mut target = Vec3::ZERO.with_y(height(Vec2::ZERO));
    let mut frames = Vec::new();
    let mut frame = 0u32;
    let mut first = true;
    let mut facing = 0.0f32;
    for segment in segments {
        let mut cut = first;
        if let Some(jump) = segment.teleport {
            target += jump;
            cut = true;
        }
        for _ in 0..segment.frames {
            // The walk is relative to the camera's current yaw (mixed facing).
            let yaw = match &mode {
                CameraMode::ThirdPersonOrbit(orbit) => orbit.yaw,
                _ => 0.0,
            };
            let speed = if segment.sprint { 7.5 } else { 4.0 };
            let walk = Quat::from_rotation_y(yaw) * Vec3::new(segment.walk.x, 0.0, -segment.walk.y);
            let velocity = walk * speed;
            target += velocity * FRAME_DT;
            target.y = height(target.xz());
            let movement = match (walk == Vec3::ZERO, segment.sprint) {
                (true, _) => MovementState::Idle,
                (false, true) => MovementState::Sprint,
                (false, false) => MovementState::Walk,
            };
            // The body keeps its heading when it stops (like the game's facing rule).
            if walk != Vec3::ZERO {
                facing = (-walk.x).atan2(-walk.z);
            }
            let input = RigInput {
                look: segment.look,
                move_input: segment.walk,
                zoom: segment.zoom,
                target: Transform::from_translation(target).with_rotation(Quat::from_rotation_y(facing)),
                target_velocity: velocity,
                movement,
                sprint: segment.sprint,
                dt: FRAME_DT,
                ..default()
            };
            let step = run_rig(&mut mode, &mut state, &input, &tuning, prefs, &world, cut);
            cut = false;
            first = false;
            assert!(step.pose.is_finite(), "frame {frame}");
            if frame.is_multiple_of(RECORD_EVERY) {
                let p = step.pose;
                frames.push(GoldenFrame {
                    frame,
                    position: p.position.to_array(),
                    rotation: p.rotation.to_array(),
                    fov_deg: p.fov_deg,
                });
            }
            frame += 1;
        }
    }
    frames
}

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("camera_golden").join(format!("{name}.ron"))
}

/// Lines describing every frame that differs by more than the tolerance (empty = equal).
fn diff(expected: &[GoldenFrame], actual: &[GoldenFrame]) -> Vec<String> {
    let mut lines = Vec::new();
    if expected.len() != actual.len() {
        lines.push(format!("frame count: expected {}, got {}", expected.len(), actual.len()));
    }
    for (e, a) in expected.iter().zip(actual) {
        let position = Vec3::from_array(e.position).distance(Vec3::from_array(a.position));
        let rotation = Quat::from_array(e.rotation).angle_between(Quat::from_array(a.rotation));
        let fov = (e.fov_deg - a.fov_deg).abs();
        if e.frame != a.frame || position > TOLERANCE || rotation > TOLERANCE || fov > TOLERANCE {
            lines.push(format!(
                "frame {}: position {:?} -> {:?} (moved {position:.4} m), rotation moved {rotation:.4} rad, fov {} -> {}",
                e.frame, e.position, a.position, e.fov_deg, a.fov_deg
            ));
        }
    }
    lines
}

fn check(name: &str, segments: &[Segment]) {
    let actual = replay(segments);
    let path = golden_path(name);
    if std::env::var("CAMERA_GOLDEN_UPDATE").is_ok_and(|v| v.trim() == "1") {
        let text =
            ron::ser::to_string_pretty(&actual, ron::ser::PrettyConfig::new().depth_limit(1)).expect("serialise");
        std::fs::create_dir_all(path.parent().expect("folder")).expect("create folder");
        std::fs::write(
            &path,
            format!("// Camera replay golden: {name}. Regenerate with CAMERA_GOLDEN_UPDATE=1.\n{text}\n"),
        )
        .expect("write golden");
        return;
    }
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing golden {} (create it with CAMERA_GOLDEN_UPDATE=1)", path.display()));
    let expected: Vec<GoldenFrame> = ron::from_str(&text).expect("parse golden");
    let lines = diff(&expected, &actual);
    assert!(lines.is_empty(), "{name}: {} pose(s) changed:\n{}", lines.len(), lines.join("\n"));
}

#[test]
fn golden_walk() {
    check(
        "walk",
        &[
            Segment::hold(30),
            Segment { walk: Vec2::Y, ..Segment::hold(180) },
            Segment { walk: Vec2::new(1.0, 1.0), ..Segment::hold(120) },
            Segment::hold(60),
        ],
    );
}

#[test]
fn golden_sprint() {
    check(
        "sprint",
        &[Segment::hold(20), Segment { walk: Vec2::Y, sprint: true, ..Segment::hold(240) }, Segment::hold(60)],
    );
}

#[test]
fn golden_orbit_and_zoom() {
    check(
        "orbit_zoom",
        &[
            Segment::hold(20),
            Segment { look: Vec2::new(0.02, 0.0), ..Segment::hold(120) },
            Segment { look: Vec2::new(0.0, 0.01), ..Segment::hold(60) },
            Segment { zoom: 0.2, ..Segment::hold(40) },
            Segment { zoom: -0.3, ..Segment::hold(40) },
            // Turn toward the wall at x = 6 and back off into it: the boom is pulled in.
            Segment { look: Vec2::new(-0.03, 0.0), ..Segment::hold(50) },
            Segment { walk: Vec2::new(-1.0, 0.0), ..Segment::hold(120) },
            Segment::hold(60),
        ],
    );
}

#[test]
fn golden_teleport_cut() {
    check(
        "teleport",
        &[
            Segment { walk: Vec2::Y, ..Segment::hold(90) },
            Segment { teleport: Some(Vec3::new(-40.0, 0.0, 25.0)), ..Segment::hold(60) },
            Segment { walk: Vec2::new(0.0, -1.0), teleport: Some(Vec3::new(10.0, 0.0, -10.0)), ..Segment::hold(90) },
        ],
    );
}

#[test]
fn golden_diff_reports_changes() {
    let a = GoldenFrame { frame: 0, position: [0.0; 3], rotation: [0.0, 0.0, 0.0, 1.0], fov_deg: 60.0 };
    let b = GoldenFrame { position: [0.0, 0.5, 0.0], ..a };
    assert!(diff(&[a], &[a]).is_empty());
    assert_eq!(diff(&[a], &[b]).len(), 1);
    assert_eq!(diff(&[a, a], &[a]).len(), 1, "count mismatch");
}

#[test]
fn replay_is_deterministic() {
    let segments = [Segment { walk: Vec2::Y, look: Vec2::new(0.01, 0.0), ..Segment::hold(100) }];
    assert_eq!(replay(&segments), replay(&segments));
}
