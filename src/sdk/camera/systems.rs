//! ECS glue of the camera pipeline (no game rules): the only code in `sdk/camera` that reads or writes
//! components. Each system calls the pure functions of `brain.rs`, `modes/` and `modifiers/`.
//!
//! `CameraSet::Solve`: [`select_live`] then [`solve_cameras`]; `Modify`: [`modify_cameras`];
//! `Collide`: [`collide_cameras`]; `Blend`: [`blend_brains`]; `Apply`: [`apply_cameras`] (also while
//! paused: keeps the last pose); `Effects`: [`apply_effects`]. Profiles: [`sync_render_profile`].

use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::light::DirectionalLightShadowMap;
use bevy::post_process::motion_blur::MotionBlur;
use bevy::prelude::*;

use super::brain::{BlendSpec, CameraBrain, Candidate, VirtualCamera};
use super::config::CameraTuning;
use super::input::RigInput;
use super::modes::CameraModeKind;
use super::modifiers::fov_kick::{FovKick, final_fov};
use super::modifiers::shake::ShakeState;
use super::modifiers::{WorldProbe, collide_frame, guard_pose, smooth_frame};
use super::pose::CameraPose;
use super::render::{GameCamera, GameRenderProfile, reset_taa_history};
use crate::sdk::physics::CameraProbe;
use crate::sdk::settings::{AccessibilitySettings, CameraSettings};
use crate::sdk::terrain::TerrainQuery;

/// Longest frame step the camera integrates (s): a stall must not produce one violent jump.
pub const MAX_CAMERA_DT_S: f32 = 0.1;

/// The entity a brain follows (excluded from the collision sweep).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraFollow(pub Entity);

/// Effects state of a real camera (shake, impulses, FOV kick) and the offsets last applied (kept while
/// paused so pausing does not pop the view).
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct CameraEffects {
    pub shake: ShakeState,
    pub fov_kick: FovKick,
    pub applied: AppliedEffects,
    /// Motion blur shutter angle to restore the frame after a cut (the cut frame has no blur).
    pub blur_restore: Option<f32>,
}

/// The effect offsets on top of the brain's pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppliedEffects {
    pub rotation: Quat,
    pub offset: Vec3,
    pub fov_add_deg: f32,
}

impl Default for AppliedEffects {
    fn default() -> Self {
        Self { rotation: Quat::IDENTITY, offset: Vec3::ZERO, fov_add_deg: 0.0 }
    }
}

/// Pure: the camera transform and vertical FOV (degrees) for a pose with effect offsets.
pub fn present(pose: &CameraPose, effects: &AppliedEffects) -> (Transform, f32) {
    let transform = Transform {
        translation: pose.position + pose.rotation * effects.offset,
        rotation: (pose.rotation * effects.rotation).normalize(),
        scale: Vec3::ONE,
    };
    (transform, final_fov(pose.fov_deg, effects.fov_add_deg))
}

/// Pure: motion blur around a cut: on the cut frame the shutter closes (the camera jump is not motion);
/// the frame after, the saved angle comes back.
pub fn cut_motion_blur(shutter_angle: &mut f32, restore: &mut Option<f32>, cut: bool) {
    if cut {
        if restore.is_none() {
            *restore = Some(*shutter_angle);
        }
        *shutter_angle = 0.0;
    } else if let Some(angle) = restore.take() {
        *shutter_angle = angle;
    }
}

/// Writes `transform` / the FOV only when they differ (no change-detection churn while paused).
fn write_view(transform: &mut Mut<Transform>, projection: &mut Mut<Projection>, wanted: Transform, fov_deg: f32) {
    transform.set_if_neq(wanted);
    let fov = fov_deg.to_radians();
    let changed =
        matches!(&**projection, Projection::Perspective(perspective) if (perspective.fov - fov).abs() > f32::EPSILON);
    if changed && let Projection::Perspective(perspective) = projection.as_mut() {
        perspective.fov = fov;
    }
}

/// `Solve`, first: each brain picks its live virtual camera; a new live camera takes over the view.
pub fn select_live(
    time: Res<Time>,
    tuning: Res<CameraTuning>,
    mut brains: Query<(Entity, &mut CameraBrain)>,
    mut cameras: Query<(Entity, &mut VirtualCamera)>,
) {
    let dt = time.delta_secs();
    for (brain_entity, mut brain) in &mut brains {
        let mine: Vec<(Candidate, CameraModeKind, Option<BlendSpec>)> = cameras
            .iter()
            .filter(|(_, camera)| camera.brain == brain_entity)
            .map(|(entity, camera)| {
                (
                    Candidate { entity, priority: camera.priority, enabled: camera.enabled },
                    camera.kind(),
                    camera.blend_in,
                )
            })
            .collect();
        let candidates: Vec<Candidate> = mine.iter().map(|(candidate, _, _)| *candidate).collect();
        let kind_of = |entity: Entity| mine.iter().find(|(c, _, _)| c.entity == entity).map(|(_, kind, _)| *kind);
        let blend_in_of =
            |entity: Entity| mine.iter().find(|(c, _, _)| c.entity == entity).and_then(|(_, _, blend)| *blend);
        let previous = brain.output;
        let selection = brain.select(
            &candidates,
            &kind_of,
            BlendSpec::from_tuning(&tuning.blends),
            &blend_in_of,
            tuning.blends.cut_settle_s,
            dt,
        );
        if let Some(entity) = selection.take_over
            && let Ok((_, mut camera)) = cameras.get_mut(entity)
        {
            if let Some(previous) = previous {
                camera.mode.take_over(&previous, &tuning);
            }
            camera.rig.reset();
            camera.snap_next = true;
        }
        if selection.cut || brain.settling() {
            for (_, mut camera) in cameras.iter_mut().filter(|(_, camera)| camera.brain == brain_entity) {
                camera.snap_next = true;
            }
        }
    }
}

/// True if the camera must be solved this frame: it is live, or the source of a running blend.
fn is_active(brain: &CameraBrain, entity: Entity) -> bool {
    brain.live == Some(entity) || brain.blend.and_then(|blend| blend.from) == Some(entity)
}

/// `Solve`: the active virtual cameras run their mode.
pub fn solve_cameras(
    tuning: Res<CameraTuning>,
    settings: Res<CameraSettings>,
    accessibility: Res<AccessibilitySettings>,
    brains: Query<(&CameraBrain, &RigInput)>,
    mut cameras: Query<(Entity, &mut VirtualCamera)>,
) {
    let prefs = settings.view_prefs(&accessibility);
    for (entity, mut camera) in &mut cameras {
        let Ok((brain, input)) = brains.get(camera.brain) else { continue };
        if !is_active(brain, entity) {
            camera.solved = None;
            continue;
        }
        let input = input.sanitized(MAX_CAMERA_DT_S);
        let output = camera.mode.solve(&input, &tuning, prefs);
        camera.solved = Some(output);
    }
}

/// `Modify`: follow smoothing.
pub fn modify_cameras(
    tuning: Res<CameraTuning>,
    settings: Res<CameraSettings>,
    accessibility: Res<AccessibilitySettings>,
    brains: Query<&RigInput>,
    mut cameras: Query<&mut VirtualCamera>,
) {
    let prefs = settings.view_prefs(&accessibility);
    for mut camera in &mut cameras {
        let Some(output) = camera.solved else { continue };
        let Ok(input) = brains.get(camera.brain) else { continue };
        let input = input.sanitized(MAX_CAMERA_DT_S);
        let snap = camera.snap_next;
        let camera = &mut *camera;
        camera.frame = Some(smooth_frame(&output, &mut camera.rig, &input, &tuning, prefs, snap));
    }
}

/// `Collide`: boom sweep (Rapier), target capsule guard, terrain clamp.
pub fn collide_cameras(
    tuning: Res<CameraTuning>,
    terrain: TerrainQuery,
    probe: CameraProbe,
    brains: Query<(&RigInput, Option<&CameraFollow>)>,
    mut cameras: Query<&mut VirtualCamera>,
) {
    for mut camera in &mut cameras {
        let (Some(output), Some(frame)) = (camera.solved, camera.frame) else { continue };
        let Ok((input, follow)) = brains.get(camera.brain) else { continue };
        let input = input.sanitized(MAX_CAMERA_DT_S);
        let exclude = follow.map(|follow| follow.0);
        let ground = |xz: Vec2| terrain.height_at(xz);
        let sweep = |start: Vec3, end: Vec3, radius: f32| probe.sweep(start, end, radius, exclude);
        let world = WorldProbe { ground: &ground, sweep: &sweep };
        let snap = std::mem::take(&mut camera.snap_next);
        let camera = &mut *camera;
        camera.step = Some(collide_frame(&frame, output.collides, &mut camera.rig, &input, &tuning, &world, snap));
    }
}

/// `Blend`: each brain's output pose from its live camera (and the blend source). A pose mid-blend is
/// kept above the ground and outside the followed target.
pub fn blend_brains(
    time: Res<Time>,
    tuning: Res<CameraTuning>,
    terrain: TerrainQuery,
    mut brains: Query<(&mut CameraBrain, &RigInput)>,
    cameras: Query<&VirtualCamera>,
) {
    let dt = time.delta_secs().min(MAX_CAMERA_DT_S);
    let ground = |xz: Vec2| terrain.height_at(xz);
    for (mut brain, input) in &mut brains {
        let pose_of = |entity: Option<Entity>| {
            entity.and_then(|e| cameras.get(e).ok()).and_then(|camera| camera.step).map(|step| step.pose)
        };
        let live_pose = pose_of(brain.live);
        let from_pose = pose_of(brain.blend.and_then(|blend| blend.from));
        let blending = brain.blend.is_some();
        if let (true, Some(pose)) = (blending, brain.blend_output(live_pose, from_pose, dt)) {
            let feet = input.sanitized(MAX_CAMERA_DT_S).target.translation;
            brain.output = Some(guard_pose(pose, feet, &tuning, &ground));
        }
    }
}

/// `Apply` (runs while paused too): the brain's pose onto the real camera; TAA history reset after cuts.
pub fn apply_cameras(
    mut brains: Query<(
        &mut CameraBrain,
        &mut CameraEffects,
        &mut Transform,
        &mut Projection,
        Option<&mut TemporalAntiAliasing>,
        Option<&mut MotionBlur>,
    )>,
) {
    for (mut brain, mut effects, mut transform, mut projection, taa, blur) in &mut brains {
        let Some(pose) = brain.output.filter(CameraPose::is_finite) else { continue };
        let (wanted, fov) = present(&pose, &effects.applied);
        write_view(&mut transform, &mut projection, wanted, fov);
        let cut = std::mem::take(&mut brain.taa_reset_pending);
        if cut {
            reset_taa_history(taa);
        }
        if let Some(mut blur) = blur {
            let effects = &mut *effects;
            cut_motion_blur(&mut blur.shutter_angle, &mut effects.blur_restore, cut);
        }
    }
}

/// `Effects`: shake, impulses and the sprint FOV kick on top of the applied pose (comfort-scaled).
pub fn apply_effects(
    time: Res<Time>,
    tuning: Res<CameraTuning>,
    settings: Res<CameraSettings>,
    accessibility: Res<AccessibilitySettings>,
    mut brains: Query<(&CameraBrain, &RigInput, &mut CameraEffects, &mut Transform, &mut Projection)>,
) {
    let dt = time.delta_secs().min(MAX_CAMERA_DT_S);
    let comfort = settings.comfort(&accessibility);
    for (brain, input, mut effects, mut transform, mut projection) in &mut brains {
        let Some(pose) = brain.output else { continue };
        let effects = &mut *effects;
        let (rotation, offset) = effects.shake.step(dt, &tuning.shake, comfort.shake_strength);
        let sprinting =
            input.sprint && input.movement.is_moving() && brain.live_kind == Some(CameraModeKind::ThirdPersonOrbit);
        let kick = effects.fov_kick.step(sprinting, comfort.fov_kick_scale, &tuning.fov, dt);
        effects.applied = AppliedEffects { rotation, offset, fov_add_deg: kick };
        let (wanted, fov) = present(&pose, &effects.applied);
        write_view(&mut transform, &mut projection, wanted, fov);
    }
}

/// The profile the settings ask for (preset + overrides + the motion blur comfort switch).
pub fn wanted_profile(
    tuning: &CameraTuning,
    settings: &CameraSettings,
    accessibility: &AccessibilitySettings,
) -> GameRenderProfile {
    let kind = settings.graphics.profile;
    let profile = tuning
        .profiles
        .get(kind)
        .with_overrides(settings.graphics.aa_override, settings.comfort(accessibility).motion_blur);
    GameRenderProfile { kind, profile }
}

/// Keeps the player's camera settings in range (any writer: settings menu, dev panel, saves).
pub fn clamp_settings(tuning: Res<CameraTuning>, mut settings: ResMut<CameraSettings>) {
    let clamped = settings.clamped(&tuning);
    if *settings != clamped {
        *settings = clamped;
    }
}

/// Re-applies the render profile when the settings or the tuning change; the profile owns the sun's
/// shadow map size while a game camera exists.
pub fn sync_render_profile(
    mut commands: Commands,
    tuning: Res<CameraTuning>,
    settings: Res<CameraSettings>,
    accessibility: Res<AccessibilitySettings>,
    shadow_map: Option<ResMut<DirectionalLightShadowMap>>,
    cameras: Query<(Entity, &GameRenderProfile)>,
) {
    let wanted = wanted_profile(&tuning, &settings, &accessibility);
    for (entity, current) in &cameras {
        if *current != wanted {
            commands.entity(entity).insert(wanted);
        }
    }
    let size = usize::try_from(wanted.profile.shadow_map_size).unwrap_or(usize::MAX);
    if let (false, Some(mut shadow_map)) = (cameras.is_empty(), shadow_map)
        && shadow_map.size != size
    {
        shadow_map.size = size;
    }
}

/// Applies a changed `camera.ron` (dev live reload, dev panel) to what was copied at spawn: the lens
/// planes and the aim camera's blend-in. The player's settings are theirs and are not overwritten.
pub fn apply_tuning_changes(
    tuning: Res<CameraTuning>,
    mut projections: Query<&mut Projection, With<GameCamera>>,
    mut cameras: Query<&mut VirtualCamera>,
) {
    for mut projection in &mut projections {
        if let Projection::Perspective(perspective) = projection.as_mut() {
            perspective.near = tuning.lens.near_m;
            perspective.far = tuning.lens.far_m;
        }
    }
    for mut camera in &mut cameras {
        if camera.kind() == CameraModeKind::Aim {
            let blend = BlendSpec { duration_s: tuning.aim.blend_s, ease: tuning.blends.curve };
            if camera.blend_in != Some(blend) {
                camera.blend_in = Some(blend);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::testing::assert_exact_eq;

    #[test]
    fn present_adds_the_effect_offsets() {
        let pose = CameraPose { position: Vec3::new(1.0, 2.0, 3.0), ..default() };
        let (plain, fov) = present(&pose, &AppliedEffects::default());
        assert_eq!(plain, pose.transform());
        assert!((fov - pose.fov_deg).abs() < 1e-6);
        let kicked = AppliedEffects { rotation: Quat::from_rotation_y(0.1), offset: Vec3::X * 0.02, fov_add_deg: 4.0 };
        let (shaken, fov) = present(&pose, &kicked);
        assert!((shaken.translation - Vec3::new(1.02, 2.0, 3.0)).length() < 1e-6);
        assert!((shaken.rotation.angle_between(pose.rotation) - 0.1).abs() < 1e-5);
        assert!((fov - pose.fov_deg - 4.0).abs() < 1e-4);
    }

    #[test]
    fn motion_blur_closes_for_the_cut_frame_only() {
        let mut angle = 0.5;
        let mut restore = None;
        cut_motion_blur(&mut angle, &mut restore, true);
        assert_exact_eq!(angle, 0.0);
        cut_motion_blur(&mut angle, &mut restore, true);
        assert_exact_eq!(angle, 0.0, "two cuts in a row keep the original angle saved");
        cut_motion_blur(&mut angle, &mut restore, false);
        assert_exact_eq!(angle, 0.5);
        assert!(restore.is_none());
        cut_motion_blur(&mut angle, &mut restore, false);
        assert_exact_eq!(angle, 0.5);
    }
}
