//! The one front-end camera (boot screen and lobby): 3D view and UI camera in one.
//!
//! `Camera3d` + `Hdr` + `Bloom` + `DepthOfField` + `IsDefaultUiCamera`. UI is drawn after
//! post-processing (`ui_pass` runs after `Core3dSystems::PostProcess`), so it is never blurred or
//! bloomed. Bloom intensity is exactly 0 until the visor powers up (the bloom pass is skipped),
//! and the depth of field's blur limit is 0 outside the push-in (identity), so the boot screen
//! looks as before. `DoF` stays on the camera so its pipelines compile during loading.
//!
//! The pose follows `CameraDriver`: wide = lerp(boot, lobby, settle), close-up = visor point +
//! offset; pose = lerp(wide, close-up, push). Without a visor part (parts stage skipped) the
//! push-in and the depth of field are skipped: the camera only settles.

use bevy::camera::Hdr;
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::post_process::dof::{DepthOfField, DepthOfFieldMode};
use bevy::prelude::*;

use crate::scene::characters::sentinel::frontend::VisorPart;
use crate::scene::ui::frontend::drivers::{CameraDriver, GlowDriver};
use crate::scene::ui::theme::FOREST;
use crate::sdk::assets::frontend::{Channel, FrontEndTuning, Pose};
use crate::sdk::assets::frontend::schema::CameraTuning;
use crate::sdk::schedule::{AppState, FrontEnd};

/// Ambient light of the front-end stage (as the old boot preview and hub cameras).
const AMBIENT_BRIGHTNESS: f32 = 120.0;

/// The front-end camera.
#[derive(Component, Debug)]
pub struct FrontEndCamera;

/// Pure: camera position and look-at point for the rig values.
pub fn rig_pose(camera: &CameraTuning, push: f32, settle: f32) -> (Vec3, Vec3) {
    let point = |pose: Pose| (Vec3::from_array(pose.position), Vec3::from_array(pose.target));
    let (boot_position, boot_target) = point(camera.boot);
    let (lobby_position, lobby_target) = point(camera.lobby);
    let settle = settle.clamp(0.0, 1.0);
    let wide_position = boot_position.lerp(lobby_position, settle);
    let wide_target = boot_target.lerp(lobby_target, settle);
    let visor = Vec3::from_array(camera.visor_point);
    let close_position = visor + Vec3::from_array(camera.closeup_offset);
    let push = push.clamp(0.0, 1.0);
    (wide_position.lerp(close_position, push), wide_target.lerp(visor, push))
}

/// Pure: bloom intensity for the visor power (0..1) and the glow pulse (0..1).
pub fn bloom_intensity(camera: &CameraTuning, visor: f32, pulse: f32) -> f32 {
    camera.bloom.rest_intensity * visor.clamp(0.0, 1.0) + camera.bloom.pulse_intensity * pulse.clamp(0.0, 1.0)
}

/// `OnEnter(FrontEnd)`: at the boot framing in `Boot`, at the lobby framing on the return trip.
pub(super) fn spawn_camera(mut commands: Commands, tuning: Res<FrontEndTuning>, state: Res<State<AppState>>) {
    let camera = &tuning.camera;
    let settle = if *state.get() == AppState::Boot {
        Channel::CameraSettle.boot_rest()
    } else {
        Channel::CameraSettle.lobby_rest()
    };
    let (position, target) = rig_pose(camera, 0.0, settle);
    let dof = camera.depth_of_field;
    commands.spawn((
        Name::new("Front-end camera"),
        FrontEndCamera,
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(FOREST),
            ..default()
        },
        Hdr,
        Bloom {
            intensity: 0.0,
            prefilter: BloomPrefilter {
                threshold: camera.bloom.threshold,
                threshold_softness: camera.bloom.threshold_softness,
            },
            // Thresholded bloom: only the glowing visor scatters.
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        },
        DepthOfField {
            mode: DepthOfFieldMode::Gaussian,
            focal_distance: position.distance(Vec3::from_array(camera.visor_point)),
            aperture_f_stops: dof.aperture_f_stops,
            max_circle_of_confusion_diameter: 0.0,
            max_depth: dof.max_depth_m,
            ..default()
        },
        AmbientLight {
            brightness: AMBIENT_BRIGHTNESS,
            ..default()
        },
        IsDefaultUiCamera,
        Transform::from_translation(position).looking_at(target, Vec3::Y),
        DespawnOnExit(FrontEnd),
    ));
}

/// Pose, depth of field and bloom from the drivers.
pub(super) fn drive_camera(
    tuning: Res<FrontEndTuning>,
    rig: Query<&CameraDriver>,
    glow: Query<&GlowDriver>,
    visor_parts: Query<(), With<VisorPart>>,
    mut cameras: Query<(&mut Transform, &mut DepthOfField, &mut Bloom), With<FrontEndCamera>>,
) {
    let Some(rig) = rig.iter().next() else { return };
    let camera = &tuning.camera;
    let has_visor = !visor_parts.is_empty();
    let (push, focus) = if has_visor { (rig.push, rig.focus) } else { (0.0, 0.0) };
    let (position, target) = rig_pose(camera, push, rig.settle);
    let visor = Vec3::from_array(camera.visor_point);
    let max_blur = camera.depth_of_field.max_blur_px * focus.clamp(0.0, 1.0);
    let (visor_power, pulse) = glow.iter().next().map_or((0.0, 0.0), |glow| (glow.visor, glow.pulse));
    let intensity = bloom_intensity(camera, visor_power, pulse);

    for (mut transform, mut dof, mut bloom) in &mut cameras {
        let wanted = Transform::from_translation(position).looking_at(target, Vec3::Y);
        transform.set_if_neq(wanted);
        let focal_distance = position.distance(visor);
        // Only real changes are written, so a settled camera does not trigger change detection.
        dof.reborrow().map_unchanged(|dof| &mut dof.max_circle_of_confusion_diameter).set_if_neq(max_blur);
        dof.reborrow().map_unchanged(|dof| &mut dof.focal_distance).set_if_neq(focal_distance);
        bloom.reborrow().map_unchanged(|bloom| &mut bloom.intensity).set_if_neq(intensity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn rig_pose_blends_framings_and_pushes_in() {
        let tuning = FrontEndTuning::fallback();
        let camera = &tuning.camera;
        let (position, target) = rig_pose(camera, 0.0, 0.0);
        assert_eq!(position, Vec3::from_array(camera.boot.position));
        assert_eq!(target, Vec3::from_array(camera.boot.target));
        let (position, target) = rig_pose(camera, 1.0, 0.3);
        let visor = Vec3::from_array(camera.visor_point);
        assert!((position - (visor + Vec3::from_array(camera.closeup_offset))).length() < 1e-5);
        assert!((target - visor).length() < 1e-5);
        assert!(position.distance(visor) >= 0.2, "near plane stays out of the head");

        let mut bright = *camera;
        bright.bloom.rest_intensity = 0.1;
        bright.bloom.pulse_intensity = 0.3;
        assert_exact_eq!(bloom_intensity(&bright, 0.0, 0.0), 0.0, "no bloom while loading");
        assert!((bloom_intensity(&bright, 1.0, 1.0) - 0.4).abs() < 1e-6);
    }
}
