//! `SENTINEL_CAMERA_GIZMOS=1`: the camera overlay. Yellow: pivot. Red: where the lens wanted to be.
//! Green: where it is. White line: the collision sweep, orange cross at the hit. Cyan box: the framing
//! target.

use bevy::color::palettes::css::{AQUA, GREEN, ORANGE, RED, WHITE, YELLOW};
use bevy::prelude::*;

use crate::logic::camera::CameraFramingTarget;
use crate::sdk::camera::{CameraBrain, CameraFollow, CameraTuning, VirtualCamera};
use crate::sdk::schedule::AppState;

const GIZMOS: &str = "SENTINEL_CAMERA_GIZMOS";
/// Marker sizes (m).
const MARK_RADIUS_M: f32 = 0.12;
const FRAMING_BOX_M: f32 = 1.0;
/// How far ahead of the lens its own marker is drawn (m).
const LENS_MARK_AHEAD_M: f32 = 0.6;

pub fn plugin(app: &mut App) {
    if std::env::var(GIZMOS).is_ok_and(|value| value.trim() == "1") {
        info!("dev camera: gizmos on");
        app.add_systems(PostUpdate, draw_camera_gizmos.run_if(in_state(AppState::InGame)));
    }
}

/// Pure: a marker at `at` stays clear of the lens (more than two marker radii away).
fn away_from_lens(at: Vec3, lens: Vec3) -> bool {
    at.distance(lens) > MARK_RADIUS_M * 2.0
}

fn draw_camera_gizmos(
    mut gizmos: Gizmos,
    tuning: Res<CameraTuning>,
    brains: Query<(&CameraBrain, &CameraFollow)>,
    cameras: Query<&VirtualCamera>,
    targets: Query<&CameraFramingTarget>,
) {
    for (brain, follow) in &brains {
        let Some(step) = brain.live.and_then(|live| cameras.get(live).ok()).and_then(|camera| camera.step) else {
            continue;
        };
        let pivot = step.frame.pivot;
        // A marker on the lens itself fills the screen with lines: skip the pivot in fixed shots and the
        // wanted lens when nothing pulled it in.
        for (at, color) in [(pivot, YELLOW), (step.wanted_position, RED)] {
            if away_from_lens(at, step.pose.position) {
                gizmos.sphere(Isometry3d::from_translation(at), MARK_RADIUS_M, color);
            }
        }
        // The lens itself is inside the camera; show it a little ahead so it is visible from the camera.
        gizmos.sphere(
            Isometry3d::from_translation(step.pose.position + step.pose.forward() * LENS_MARK_AHEAD_M),
            MARK_RADIUS_M * 0.5,
            GREEN,
        );
        gizmos.line(pivot, step.wanted_position, WHITE);
        if let Some(hit) = step.hit_m {
            let at = pivot + (step.wanted_position - pivot).normalize_or_zero() * hit;
            gizmos.sphere(Isometry3d::from_translation(at), tuning.collision.radius_m, ORANGE);
        }
        if let Ok(CameraFramingTarget(Some((_, at)))) = targets.get(follow.0) {
            gizmos.cube(Transform::from_translation(*at).with_scale(Vec3::splat(FRAMING_BOX_M)), AQUA);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_on_the_lens_are_skipped() {
        let lens = Vec3::new(1.0, 2.0, 3.0);
        assert!(!away_from_lens(lens, lens), "fixed shot: pivot = lens");
        assert!(!away_from_lens(lens + Vec3::X * MARK_RADIUS_M, lens), "inside two radii");
        assert!(away_from_lens(lens + Vec3::Z * 3.0, lens), "orbit pivot / pulled-in lens");
    }
}
